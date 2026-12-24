# How SES handles events

[简体中文](architecture.zh-CN.md) · [Manual](../README.md) · [Build guide](README.md) · [Testing](testing.md) · [IPC](../integration/ipc.md)

Follow a click from a Wayland surface to a service and back to the next frame. [App](../../src/wayland/mod.rs) owns Wayland objects, focus, the shell and rendering on the main thread. Workers send snapshots and wakeups. The compositor owns the windows, keyboard shortcuts and display layout.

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

## What wakes the main thread

[main.rs](../../src/main.rs) routes commands to the client, daemon or offline tools. The daemon loads a configuration, watches it where possible, connects to Wayland and binds the [required interfaces](../integration/compositors.md), IPC endpoints and renderer. Each [output](../../src/wayland/handlers.rs) has a `Screen`. A bar reserves height. Pointer-opened panels use on-demand focus. Shortcut invocations and editors can request keyboard focus directly. No extra surface intercepts desktop clicks. Wallpaper, tooltips, notifications and OSD have their own lifetimes.

`calloop` dispatches Wayland input, sockets, file changes and worker signals. After dispatch, SES reconciles desktop subscriptions, updates changed service demand, processes deadlines, publishes observations and paints dirty surfaces. It synchronizes the input method before waiting. The visible clock schedules a minute boundary, playing media can request seconds, and tooltips, OSD, service timeouts and reconnects add deadlines. A frame callback permits an update. A buffer release permits reuse.

[Feed](../../src/wayland/desktop.rs) implements [Compositor](../../src/backend/compositor.rs). An unconfirmed niri connection in auto mode can give way to [Wayland](../../src/wayland/desktop/protocols.rs). The workspace manager and individual toplevels commit state at their own `Done` events. Retaining output objects and resolving their names at read time supports late names and renames. Ambiguous focus produces no inferred output.

## From a panel to a service

[Shell](../../src/ui/interaction.rs) uses a [Backend](../../src/backend/mod.rs) with common [state, health and feedback](../../src/backend/model.rs). The default [Native adapter](../../src/backend/native/mod.rs) combines bar, panel, stream, key, indicator and background demand per provider. Audio and microphone share one. `None` detaches, `Some(false)` asks for a summary and `Some(true)` for details. When the last consumer leaves, the provider can unsubscribe and an unused worker can exit. [Mock](../../src/backend/mock.rs) is selected explicitly for interactive tests. Offline previews also use it to draw PNGs through the same UI without Wayland.

The [supervisor](../../src/backend/native/supervisor.rs) shares a current-thread Tokio runtime across adapters. A watch channel holds the latest plan. Each command queue holds eight requests. An epoch identifies a subscription and a revision identifies the state behind a command. The [bus pool](../../src/backend/native/bus.rs) watches owners. Cancelling an adapter discards its pending commands.

### Example of a power profile change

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

If a mode disappears, never reinterpret the old row number as a new choice. Refresh the snapshot and clear stale focus and gestures. [Private bus tests](../../scripts/devices/test_profiles.py) include a withdrawn choice, denied write and an acknowledged change that did not take effect.

## From state to pixels

[Layout](../../src/layout.rs) measures each declared bar group in logical pixels. Version 2 reserves space for the clock only if present. Each slot determines both the drawing rectangle and the hit target. Text, percentages and tray cells can shrink before lower-priority controls leave the bar.

Each [Frame](../../src/ui/mod.rs) holds a scene, targets and scroll bounds. Scrolling moves graphics, targets and slider tracks together. [Input](../../src/wayland/input.rs) uses the accepted targets for hover, captures a drag target and rechecks clicks and scrolls. While a frame is queued, old targets stay valid until the replacement is accepted, even if pixels match.

[Text](../../src/render/text.rs) uses explicit files or Fontconfig, cosmic-text shaping and Swash masks. Ellipses respect grapheme boundaries. [IME](../../src/wayland/ime.rs) and drawing share text measurements. Private labels bypass the shaped-line cache. [Damage tracking](../../src/render/mod.rs) bounds the changed area. tiny-skia replays intersecting primitives in order. A [buffer slot](../../src/wayland/surface.rs) needs repainting relative to its own contents, while compositor damage refers to the last submission. [Render tests](../../tests/render.rs) compare this with a full redraw.

## Reloading without losing the current desktop

[Config](../../src/config.rs) reads one regular UTF-8 TOML file up to 1 MiB. It applies defaults, rejects unknown keys and validates field combinations. Asset paths follow that file. `bar_for` and [display settings](../../src/config/display.rs) merge output overrides independently. [Themes](../../src/config/theme.rs) resolve the preset, palette and flat keys in order before contrast checks. [Exports](../../src/theme.rs) share those roles.

[inotify](../../src/wayland/watch.rs) tracks candidate files, renames and generation links. A [worker](../../src/wayland/reload.rs) stages changes before applying them. A later event supersedes a pending read. Invalid edits keep the prior configuration and trigger input-transparent feedback. Independent changes keep panel state. [Wallpaper jobs](../../src/wayland/wallpaper.rs) share one decode per distinct visible path. An explicit reload also refreshes assets.

## Connections and cleanup

[Server::bind](../../src/ipc.rs) locks a private per-display directory. The [client](../../src/ipc/observe.rs) can resume subscriptions after transport failure but never replays a key. Keep diagnostics free of private content. See [IPC](../integration/ipc.md) for framing.

| Endpoint | Request path | Lifetime |
| --- | --- | --- |
| `v1.sock` | Unix datagrams for `open`, `toggle`, `close`, `reload`, `stats` and `quit`. Requests are capped at 2,048 bytes. | `App::control` handles ordinary commands. Reload replies wait for the worker. The client read timeout is 2 seconds, or 10 for reload. |
| `v1.events` | Unix streams for `get`, `subscribe` and `key`. Each client sends one newline-delimited request of at most 1,024 bytes. | [Readers](../../src/wayland/observe.rs) check the peer UID, limit concurrent clients to 32, and drop slow readers. Replies are capped at 4,096 bytes per line. A disconnect releases the reader’s demand. |

| Resource | Lifetime or limit |
| --- | --- |
| [Text and mask caches](../../src/cache.rs) | Up to 512 shaped lines / 1 MiB and 2,048 masks / 4 MiB. Eviction removes roughly the least recently used quarter under pressure. Oversized values can be drawn without retaining them. |
| [Launcher icons](../../src/ui/search.rs) | Up to 48 entries / 512 KiB per launcher cache. Payload budgets exclude hash tables, font mappings, shaping internals and images still referenced elsewhere. |
| [Wallpaper](../../src/wayland/wallpaper.rs) | A generation has a decoded image budget of 64 × 1,024 × 1,024 pixels. |
| Private surfaces | Wipe owned private storage when available. Leaving a private panel detaches its buffer pool. Never modify a buffer that the compositor may still be reading. Other clients may hold separate copies. |

After resume, [logind or a timerfd fallback](../../src/backend/native/resume.rs) triggers revalidation. The fallback compares boot and monotonic time after a clock discontinuity and re-arms the descriptor. If neither mechanism is available, resume detection is unreliable.

Keep approval prompts tied to a live operation. External authentication releases panel keyboard capture. Pairing must not silently grant trust, and link establishment alone cannot confirm a usable service.

[Launcher execution](../../src/launcher/exec.rs) parses desktop entries into arguments. A missing D-Bus service or method can fall back to a valid desktop entry command. A refusal or timeout never triggers a second launch. Under a user service, [direct, terminal and action launches](../../src/launcher/service.rs) use separate transient application units. A manager error must not trigger a second local launch. Outside service management SES reaps direct children in independent process groups. Helpers owned by SES remain subject to service cleanup.

Unplugging a display drops its surfaces and cancels interactions on it. On `quit` the loop closes streams, drops input method state and attempts a final flush. Dropping the server removes the sockets and releases the lock.
