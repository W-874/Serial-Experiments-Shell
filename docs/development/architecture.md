# How SES processes a desktop event

The workspace has two packages. The root builds the `ses` binary and the library it exercises in integration tests. [ses-components](../../crates/components/src/lib.rs) owns the transport-independent list, session and revision contracts used by the nearby fixture. It has no dependency on the window system, renderer or native service clients.

```mermaid
flowchart LR
  CLI[ses CLI] --> IPC[Local socket]
  IPC --> Loop[calloop / Wayland]
  Wayland[Seat and output events] --> Loop
  Feed[niri or Wayland protocols] --> Desktop
  Desktop --> UI[Shell and Layout]
  Loop --> UI
  UI -->|Demand and commands| Backend
  Backend --> Native
  Backend --> Mock
  Native --> State
  Mock --> State
  State --> UI
  UI --> Frame[Scene and targets]
  Frame --> Renderer[CPU renderer]
  Renderer --> SHM[Wayland SHM slots]
  Renderer --> PNG[Offline preview]
```

## Process and ownership

[main.rs](../../src/main.rs) separates offline commands from daemon and client work. A daemon runs one [calloop event loop](../../src/wayland/mod.rs). Wayland dispatch, IPC, file changes, timeouts and worker pings reach the same thread. The loop checks compositor subscriptions, merges device demand, expires deadlines, publishes observations and paints dirty surfaces. Input, focus, clipboard and IME state remain on this side of the thread boundary. A frame callback releases queued work. The clock, media progress and tooltip delays have separate deadlines.

Each output has a screen and a set of optional layer surfaces. The bar reserves space. A panel takes keyboard focus while an outside input surface receives dismissals on uncovered areas. Its transparent buffer is 1×1 with viewporter. Without viewporter the fallback needs a logical-screen-sized transparent buffer. Notifications, wallpaper, tooltip and OSD have separate lifetimes. An external authentication prompt releases keyboard capture. Removing a screen drops its surfaces and cancels interaction tied to them.

The [desktop feed](../../src/wayland/desktop.rs) projects output-local workspaces and titles. Auto mode can fall back from an unconfirmed niri connection. Generic workspace snapshots commit at manager Done, toplevel snapshots at per-window Done. They refer to Wayland output objects. Resolving names at read time handles late names and renames without exposing half a transaction. Removal prunes old identities. When focus is ambiguous the adapter avoids guessing. Only the compositor places windows and binds global shortcuts.

## From a click to a device

[Shell](../../src/ui/interaction.rs) combines the active page, history, selection, focus, scroll and backend state. [Layout](../../src/layout.rs) decides which modules fit and which go to the control center. Views emit logical primitives and targets together. Clicks and keys translate to an action. Recheck the revision and current object identity before writing. Never replay a stale action against an item that happens to occupy the old row.

[Backend](../../src/backend/mod.rs) exposes the same observations, availability, commands and feedback to both modes. Mock supplies deterministic data and simulates actions. It cannot establish real clipboard, tray or activation interoperability. Native receives the union of demands from bars, panels, observers, shortcuts, OSD and explicitly enabled background roles. A clock-only bar needs no device worker.

The [supervisor](../../src/backend/native/supervisor.rs) runs adapters on a shared current-thread Tokio runtime. Watch channels carry the latest plan, bounded queues carry commands and snapshots wake the main loop. A provider sees only its relevant settings. The [bus pool](../../src/backend/native/bus.rs) shares connections, checks unique senders and releases connections after the last consumer. A lost service owner invalidates old operations. logind resume signals or a cancel-on-clock-change timerfd trigger revalidation. The fallback compares boot and monotonic time and re-registers after cancellation. Permanent timerfd restrictions without logind prevent reliable resume detection.

## Configuration, display lists and assets

The [parser](../../src/config.rs) rejects unknown settings and resolves output overrides and colors. Nix modules serialize the same TOML and run the native checker where executable. The [reload worker](../../src/wayland/reload.rs) coalesces changes, prepares fonts and cover data off-thread, then publishes a valid candidate. Errors retain the last working state. A palette change preserves the open panel. Explicit reload also refreshes overwritten wallpaper images. Wallpaper decoding has a separate bounded worker so previous pixels can stay visible during replacement.

[Scene](../../src/render/mod.rs) stores ordered primitives. Input and IME measurements share the font database used for rendering. Text shaping and glyph masks are distinct from color choices. Font changes replace the shaper. Private search text bypasses the label cache. A layer tracks its last submission separately from each free buffer's age. Compute compositor damage relative to the former and redraw relative to the latter. Replaying the ordered intersecting primitives preserves overlaps and erases old ink. Fractional scaling happens at the buffer boundary. [Pixel tests](../../tests/render.rs) compare the result with complete draws.

Each interactive surface keeps the targets associated with its accepted layout. Hover tests reuse that list. Clicks validate current state, and queued layouts only replace targets on acceptance. Wallpaper checks the front scene before rebuilding it. A single bounding rectangle keeps damage accounting simple but may repaint gaps between changes.

[Payload caches](../../src/cache.rs) evict the coldest quarter in batches to amortize selection. Shaped lines are limited to 512 entries and 1 MiB, masks to 2,048 and 4 MiB, and per-launcher icons to 48 and 512 KiB. Font mappings, hash tables and referenced images cost extra. Wallpaper decoding has a separate 64-million-pixel budget per generation and retains the last usable picture during replacement.

## Boundaries worth preserving

- [IPC v1](../integration/cli.md) is local to the user and display. Its diagnostics omit queries, credentials and clipboard content. Keep script contracts separate from internal counters.
- Keep approval prompts tied to one live operation. Never auto-approve a radio operation, trust a device as a side effect of pairing, or treat an established link as proof of application readiness.
- Minimize sensitive copies. Wipe private data on release where owned. Never overwrite a buffer still held by the compositor. Retiring a private panel detaches its old buffer pool. This cannot erase copies held by another client.
- [Launcher execution](../../src/launcher/exec.rs) parses desktop entries into arguments. D-Bus activation remains with the application service. Under a user service, direct, terminal and action launches use separate transient app units. A manager error must not cause a second local launch. Outside service management SES reaps direct children in independent process groups. Helpers owned by SES stay subject to service cleanup.
- [Theme export](../integration/themes.md) reads color values into static templates. It never executes a template or accesses a user's desktop to apply it.
