# Architecture and event flow

[简体中文](architecture.zh-CN.md) · [Development guide](README.md) · [CLI and IPC](../integration/cli.md) · [Measurements](../performance/README.md)

The `ses` daemon is a Wayland client. The compositor places windows, manages workspaces and binds global shortcuts. SES creates layer surfaces, displays state and forwards explicit actions. A clock-only bar and a desktop with several background roles use the same process and event loop. The configuration and current consumers determine which services run.

```mermaid
flowchart TD
    CLI["ses CLI"] --> Local["v1.sock / v1.events"]
    Local --> App["App / calloop"]
    Input["Wayland seat and outputs"] --> App
    Feed["Feed / compositor state"] --> App
    Config["Config / reload worker"] --> App
    App --> UI["Shell / Layout"]
    UI -->|Demand and Command| Backend["Backend"]
    Backend --> Native["Native / supervisor"]
    Backend --> Mock["Mock"]
    Native -->|Snapshot and feedback| App
    Mock -->|State| UI
    UI --> Frame["Frame = Scene + targets"]
    Frame -->|Targets| InputMap["Hit testing"]
    InputMap --> App
    Frame -->|Scene| Render["Renderer"]
    Render --> SHM["Wayland SHM"]
    Preview["Offline preview / Mock"] --> UI
    Render --> PNG["PNG preview"]
```

## Startup and shutdown

1. [main.rs](../../src/main.rs) routes offline commands, IPC clients and the daemon. `ses render` builds a preview using simulated data. It shares the UI and CPU renderer with the daemon and writes a PNG without connecting to a compositor.
2. [wayland::run](../../src/wayland/mod.rs) selects a configuration path, installs a file watch if possible and loads the configuration. It connects to Wayland and binds the compositor, `zwlr_layer_shell_v1` and `wl_shm`. Fractional scale, viewporter and text input are optional. The daemon binds its IPC endpoints, creates a `Shell` with either `Native` or `Mock`, and prepares the renderer.
3. [Output handlers](../../src/wayland/handlers.rs) populate a `Screen` per output. Layer surfaces are created as needed. The bar reserves its height. A panel normally takes keyboard focus. A separate transparent input surface handles clicks outside it. Notifications, wallpaper, tooltips and the on-screen display (OSD) have independent lifetimes.
4. Removing an output drops its surfaces and cancels interactions tied to it. After `ses quit` the loop closes stream clients, drops input method state, attempts a final Wayland flush and returns. Dropping the IPC server removes its sockets and releases the per-display lock.

## The event loop

The `App` on the main thread owns Wayland objects, input focus, UI state and rendering. `calloop` dispatches Wayland events, local sockets, the configuration watch and wakeups from workers. After a dispatch, the loop reconciles desktop subscriptions, updates device demand when dirty, processes deadlines, publishes observations and paints if needed. It then synchronizes the input method and waits for the earliest deadline or the next event.

The clock schedules the next minute boundary when visible. Playing media can request second ticks. Tooltip delays, OSD expiry, service deadlines and reconnects contribute their own deadlines. A Wayland frame callback permits a queued update to proceed. The callback does not imply that the previous shared buffer is free for reuse.

[Feed](../../src/wayland/desktop.rs) implements [Compositor](../../src/backend/compositor.rs) for the selected source. Auto mode can fall back from an unconfirmed niri socket to [Wayland protocols](../../src/wayland/desktop/protocols.rs). Workspace state commits at the manager’s `Done` event and toplevel state at each window’s `Done` event. The adapter retains output objects and resolves names when reading a committed snapshot. This handles late names and renames while keeping in-progress transactions out of the UI. Ambiguous focus can yield no focused output.

## Configuration, themes and reloads

[Config::parse](../../src/config.rs) deserializes TOML with defaults and unknown-field checks, then validates cross-field constraints. `Config::load` limits reads to regular files up to 1 MiB and resolves local assets relative to the file. SES selects a single XDG file. An invalid user file stops startup even when a system file exists. `bar_for` overlays the specified output fields on the global bar. [Display settings](../../src/config/display.rs) resolve OSD and wallpaper overrides separately.

The [theme parser](../../src/config/theme.rs) resolves a preset, applies `theme.palette` values and gives legacy flat `theme` keys final precedence. The `ses` preset derives missing surface, border, success and warning colors for compatibility. Contrast checks run before the UI receives a resolved `Theme`. [Static exports](../../src/theme.rs) use the same color roles. Template substitution does not execute commands.

[The inotify watcher](../../src/wayland/watch.rs) follows directory changes, editor renames and configuration symlinks. An explicit `ses reload` also works without the watcher. The [reload worker](../../src/wayland/reload.rs) prepares a candidate and changed font or cover data off the event thread. Changes during a read trigger one trailing read before publication. The daemon acknowledges explicit requests after publication or reports failure while retaining the previous configuration. A palette-only update preserves the open panel. An explicit reload also invalidates same-path wallpapers. [Wallpaper decoding](../../src/wayland/wallpaper.rs) runs separately and can keep the previous picture until replacement succeeds.

## IPC boundaries

[Server::bind](../../src/ipc.rs) locks a private directory under `XDG_RUNTIME_DIR` scoped to the display. Both protocols use version 1 JSON with a request ID. The CLI checks both on the response.

| Endpoint | Request path | Lifetime |
| --- | --- | --- |
| `v1.sock` | Unix datagrams for `open`, `toggle`, `close`, `reload`, `stats` and `quit`. Requests are capped at 2,048 bytes. | `App::control` handles ordinary commands. Reload replies wait for the worker. The client read timeout is 2 seconds, or 10 for reload. |
| `v1.events` | Unix streams for `get`, `subscribe` and `key`. Each client sends one newline-delimited request of at most 1,024 bytes. | [Readers](../../src/wayland/observe.rs) checks the peer UID, limits concurrent clients to 32, and drops slow readers. Replies are capped at 4,096 bytes per line. A disconnect releases the reader’s demand. |

A subscription publishes the initial snapshot and then changes. The [client](../../src/ipc/observe.rs) can retry an established subscription after an I/O failure with bounded backoff. It never automatically replays a hardware key. Keep observations limited to redacted fields. Avoid exposing queries, credentials, clipboard contents or unfiltered service errors through diagnostics.

## Service backends and resource ownership

[Shell](../../src/ui/interaction.rs) owns a [Backend](../../src/backend/mod.rs). Both implementations expose [State, Health and Feedback](../../src/backend/model.rs). A provider may serve several modules. For example, the audio provider serves both `audio` and `microphone`. A missing provider, an unsupported action and a pending command need distinct UI states.

- [Mock](../../src/backend/mock.rs) supplies deterministic state and simulates commands. It exercises layout, navigation and feedback without device writes. A Mock daemon still needs Wayland. Use private native tests to verify service ownership, clipboard transfers and application activation.
- [Native](../../src/backend/native/mod.rs) folds demand from configured bar items, open panels, IPC readers, hardware keys, OSD and enabled background roles into per-provider plans. `None` detaches a provider. `Some(false)` requests summary data and `Some(true)` requests detail. The last consumer releases its subscription. Without any provider demand the shared service worker is unnecessary.
- The [supervisor](../../src/backend/native/supervisor.rs) runs adapters on a shared current-thread Tokio runtime. A watch channel holds the latest plan. Each provider’s command queue holds eight requests. Published snapshots wake the event loop. A plan epoch separates successive subscriptions, while a revision identifies the observed state used for a command. The [bus pool](../../src/backend/native/bus.rs) shares connections and watches service owners. Cancelling an adapter discards its pending commands.
- After resume, [logind or a timerfd fallback](../../src/backend/native/resume.rs) triggers revalidation. The fallback compares boot and monotonic time after a clock discontinuity and re-arms the descriptor. If neither mechanism is available, resume detection is unreliable.

### Trace one power-profile change

The [battery panel](../../src/ui/services.rs) requests profiles only when `modules.power-profiles` is enabled. A standalone profiles panel can also request this provider without a battery. The [adapter](../../src/backend/native/profiles.rs) subscribes before taking the initial snapshot. It checks the revision, current owner, advertised choices and active profile before writing. A successful D-Bus method reply alone cannot confirm the new mode.

```mermaid
sequenceDiagram
    participant UI as Shell
    participant N as Native
    participant P as Profiles adapter
    participant D as D-Bus owner
    UI->>N: Demand for PowerProfiles
    N->>P: Plan with epoch
    P->>D: Subscribe and read properties
    D-->>P: Advertised modes and active mode
    P-->>N: Ready snapshot with revision
    N-->>UI: Wake loop and apply snapshot
    UI->>N: Command::Profile
    N->>P: Request with revision
    P->>D: Recheck owner and choices
    alt Selection still valid and different
        P->>D: Set ActiveProfile
        P->>D: Read back active profile
        P-->>N: Fresh state and feedback
    else Selection invalidated
        P-->>N: Invalidate selection without writing
    end
    N-->>UI: Refresh visible rows
```

If a row disappears, its former index cannot identify another valid target. Invalidate the old focus or gesture, refresh the snapshot and let the user choose again. See [the private-bus tests](../../scripts/devices/test_profiles.py) for a withdrawn choice, a denied write and a service that acknowledges a change without applying it.

## Layout, input and rendering

1. [Layout::measure](../../src/layout.rs) works in logical pixels per output. It reserves the center clock, places launcher, workspace and title slots and fits the right side. When space runs out it reduces tray cells, hides percentage values, then removes lower-priority entries. Eligible hidden actions can enter the control center. The layout recalculates when the control-center button itself needs space.
2. A [Frame](../../src/ui/mod.rs) couples an ordered `Scene` with hit targets and scroll bounds. Scrolling translates graphics, target rectangles and slider tracks together. [Input handling](../../src/wayland/input.rs) reuses accepted targets for hover. Dragging keeps the captured target. Clicks and scrolling recheck current state. A queued surface keeps its old targets until it accepts a new frame, even if the replacement pixels will be identical.
3. [Text rendering](../../src/render/text.rs) resolves a small set of faces via explicit paths or Fontconfig. `cosmic-text` shapes a line with fallback. Ellipsis fitting respects grapheme boundaries. Swash supplies glyph masks. The renderer and [input method](../../src/wayland/ime.rs) share text metrics. Private labels bypass the shaped-line cache to keep queries and clipboard previews out of string keys.
4. [Scene::damage](../../src/render/mod.rs) computes a bounding rectangle that can include unchanged pixels. The CPU renderer replays intersecting primitives in order with `tiny-skia`. [Surface buffers](../../src/wayland/surface.rs) scale logical coordinates at the buffer boundary. Report compositor damage relative to the last submission, but repaint a free slot relative to its own, possibly older, contents. [Rendering tests](../../tests/render.rs) compare incremental output to full draws.

## Memory and process boundaries

| Resource | Lifetime or limit |
| --- | --- |
| [Text and mask caches](../../src/cache.rs) | Up to 512 shaped lines / 1 MiB and 2,048 masks / 4 MiB. Eviction removes roughly the least recently used quarter under pressure. Oversized values can be drawn without retaining them. |
| [Launcher icons](../../src/ui/search.rs) | Up to 48 entries / 512 KiB per launcher cache. Payload budgets exclude hash tables, font mappings, shaping internals and images still referenced elsewhere. |
| Wallpaper and dismissal | A generation has a decoded image budget of 64 × 1,024 × 1,024 pixels. The outside-click buffer is 1 × 1 with viewporter. Without it the buffer covers the logical screen. |
| Private surfaces | Wipe owned private storage when available. Leaving a private panel detaches its buffer pool. Never modify a buffer that the compositor may still be reading. Other clients may hold separate copies. |

Keep approval prompts tied to a live operation. External authentication releases panel keyboard capture. Pairing must not silently grant trust, and link establishment alone cannot confirm a usable service.

[Launcher execution](../../src/launcher/exec.rs) parses desktop entries into arguments. D-Bus activation stays with the application service. Under a user service, [direct, terminal and action launches](../../src/launcher/service.rs) use separate transient application units. A manager error must not trigger a second local launch. Outside service management SES reaps direct children in independent process groups. Helpers owned by SES remain subject to service cleanup.
