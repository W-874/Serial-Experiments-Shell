# System tray

[简体中文](tray.zh-CN.md) · [Manual](../README.md) · [Modules](README.md) · [Control center](panels.md) · [Multiple monitors](display.md)

The tray shows icons and menus from running applications. It starts off disabled. To put it at the right of the bar, enable the module and add `"tray"` to `bar.right`. The following example replaces the whole right side with just the tray.

```toml
[modules]
tray = true

[bar]
right = ["tray"]
```

There's no empty space reserved for the tray. The first icon appears when an application publishes an active StatusNotifierItem. If you already have a tray in another bar, both can show the same icons. To stop SES hosting them, turn off `modules.tray`. Hiding the bar leaves the host running. The tray is independent of [notifications](notifications.md).

## Show fewer icons

This layout shows up to four icons. On `DP-1`, the tray moves into the control center instead. Replace the name with one from `ses stats`.

```toml
[modules]
tray = true

[tray]
maxItems = 4

[bar]
right = ["tray", "audio", "control-center"]

[outputs."DP-1"]
right = ["audio", "control-center"]

[controlCenter]
autoCollect = true
order = ["tray"]
```

`maxItems` counts application icons, from 1 to 64, with 64 as the default. A fifth application in this example adds a **更多应用** arrow on a wide screen. Each cell takes 28 logical pixels. On a narrower screen SES may fold more icons, leave only the arrow or hide the tray. The control center can collect a hidden tray unless excluded. It skips a visible tray even if pinned.

## Use icons and menus

![Application menu with a More submenu, checked option and disabled item](../../assets/screenshots/tray.png)

Hover for the title. An underline means the application requests attention. SES skips `Passive` items. If it can't load an image it uses the first non-space character of the title.

- Left- or right-click an icon with a menu to open it. Click again to close. Use the arrow for folded applications.
- Without a DBusMenu, a left click asks the application to activate or, for `ItemIsMenu`, to open its context menu. A right click asks for the context menu. Wayland doesn't supply a global pointer position, so SES sends coordinates (0, 0).
- Middle-click sends `SecondaryActivate`. The wheel sends vertical `Scroll`, even on a folded row. The application decides how to handle these requests.
- Move with Up and Down or Tab and Shift+Tab. Home and End jump to the ends. Enter or Space activates the selection. Right requests a menu or opens a submenu. Unlabelled actions are hidden and disabled rows can't be activated.
- With a visible icon's menu open, Page Up and Page Down cycle between visible icons with menus. Left or Esc goes back one level, returns to folded items or closes the menu. You can also click the back heading.

## Open the tray from a shortcut

Bind `ses toggle tray` or run `ses open tray`. Add `--output DP-1` for one display. SES first opens the folded items. If all are visible it chooses the first application with a DBusMenu. If none has one, it requests the first application's context menu, so there may be no SES panel. With no items the command returns `unavailable`.

Use `ses get tray --json` or `ses subscribe tray --json` in sh, Bash, zsh or fish. `count` includes folded items and excludes passive ones. Compare it with `outputs[].trayVisible` in `ses stats`. `attention` and `icons` count items requesting attention and items with images. `menu`, `entries` and `canBack` describe the open menu. IPC omits titles and labels and can't invoke arbitrary menu actions.

## If an icon or menu is missing

Check whether the application has a tray option. SES understands the KDE and freedesktop StatusNotifierItem interfaces and `com.canonical.dbusmenu`. XEmbed-only icons need a separate bridge. A running tray with zero items is normal when no application has registered. In read-only mode the host is off.

If you see a letter or a dot, the application has registered but SES could not load its icon. Compare `count` and `icons` in `ses get tray --json`. SES can look up a theme name or use a supplied bitmap up to 256 × 256. An application that sends only a 512 × 512 bitmap will get a text label. For a PNG supplied by path, SES only accepts restricted files owned by you at `$XDG_RUNTIME_DIR/tray-icon/tray-icon-*.png`. An image in the application cache or a custom theme directory will be ignored.

Menus belong to applications. A menu can disappear when its application changes the layout or loses the bus name. Reopen it to see the new choices. Commands already sent may have taken effect.

### Sharing a session bus

SES needs a [local session bus](../integration/environment.md) and permission to register its host and contact applications. It tries `org.kde.StatusNotifierWatcher`, then `org.freedesktop.StatusNotifierWatcher` at `/StatusNotifierWatcher`. It registers with the first existing watcher. If neither exists, SES tries to provide both names without replacing another owner. Disabling the module releases those names. Applications may need to register again.

SES follows up to 64 registrations, batches signals and loads named icons as needed. It tracks menu ownership and loads one level at a time, up to 128 children per level and eight levels including the root. Closing the menu releases rows and subscriptions.
