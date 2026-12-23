# Panels, calendar and control center

[简体中文](panels.zh-CN.md) · [Manual](../README.md) · [Modules](README.md) · [Bar](bar.md) · [Keyboard shortcuts](../integration/compositors.md)

Click the time for the **hub**, which brings together the calendar, media and recent notifications. Open the **control center** for device controls and shortcuts. Both work with the bar turned off.

## Open and close a panel

Run `ses open hub` to open the hub or `ses toggle hub` to use the same shortcut for opening and closing it. Repeating `open` on the same screen leaves the panel open. Opening another panel replaces it, even on a second monitor. Add `--output DP-1` to choose a [display](display.md) by name.

Click outside to dismiss most panels. Esc goes back one level or closes the top-level panel. `ses close` closes it from any level.

A panel takes keyboard focus while it's open. In a list, use Tab and Shift+Tab or Up and Down to move, Home and End to jump, and Enter or Space to activate a control. With nothing selected, the first Enter moves focus to a control. Use the wheel or Page Up and Page Down for longer lists. The wheel over a slider changes its value. Over notifications it scrolls through history. The [launcher](launcher.md) has its own search keys.

## Hub

`ses open clock` and `ses open hub` open the same panel. Its switch is `modules.clock`. If you turn it off, you can still open each enabled section directly.

- The **calendar** shows the current month.
- The [player](media.md) appears when a player on the session bus has a track. Playback progress updates when the player reports its position.
- [Notification history](notifications.md) is off by default. When SES handles notifications, the hub shows up to two entries below a player or four without one. This section is absent in read-only mode.

The calendar sits beside the other sections when there are at least 720 logical pixels of width and stacks with them on a narrow display. With no player you may see an empty state. If calendar and media are both disabled and notifications are unavailable, the clock still tells time but the hub cannot open.

To let SES handle notifications without popup banners, merge the following into your configuration. History stays active with the hub closed. If another program already handles notifications, leave the module off to keep that arrangement.

```toml
[modules]
notifications = true

[notifications]
popups = false
historyLimit = 12
```

## Calendar

`ses toggle calendar` opens just the month view, handy when you're sharing a screen. Weeks start on Monday. The current day is highlighted and the grid accommodates six weeks.

Click the arrows or press Left and Right to change months. When the media seek bar has focus, those keys seek instead. Click the year and month to return to today, or focus the heading with Tab and press Enter. Dates use the local system clock. The calendar has no event editor or account sync.

To keep the calendar on a shortcut without a clock button or hub, use this configuration.

```toml
[modules]
clock = false
calendar = true
```

## Control center

Click the control center or run `ses toggle control-center`. Each screen has its own list, based on what fits on its bar. You can devote the whole right side to one button with `right = ["control-center"]` under `[bar]`.

![A control center with pinned microphone, clipboard and lock buttons](../../assets/screenshots/controls.png)

This layout leaves network and audio on the bar, puts brightness and battery at the top of the list, and pins microphone and lock below it.

```toml
[bar]
right = ["network", "audio", "control-center"]

[controlCenter]
pinned = ["microphone", "lock"]
order = ["brightness", "battery"]
exclude = ["display", "keyboard"]
```

- `pinned` keeps a button even if it already appears on the bar. A visible tray is never duplicated.
- `autoCollect` defaults to `true`. It adds enabled controls missing from the visible bar above the pinned buttons. Set it to `false` for pinned buttons alone.
- `order` puts the named rows first. The rest follow the order below.
- `exclude` hides items from this panel only. An item can't be both excluded and pinned.

The usual choices, in collection order, are `bluetooth`, `network`, `audio`, `brightness`, `battery`, `power`, `microphone`, `display`, `keyboard`, `lock`, `tray` and `clipboard`. Disabled modules are skipped. Each control appears once in the panel. If the list and pinned area are both empty the bar button disappears. The command can still open an empty panel.

Click a row for details and use the back arrow or Esc to return. For audio and brightness, click the leading icon or adjust the slider directly. The wheel and the Left and Right keys on a focused slider change it by two percentage points. The microphone button toggles mute. Lock asks for [confirmation](session.md).

## Display and keyboard hints

The default shortcuts include the microphone, display, keyboard and lock. Display and keyboard tell you where to change monitor arrangements and keyboard layouts in the compositor. They don't open a settings application or change devices.

To remove these two hints everywhere, turn off their modules. For different bar layouts and backgrounds, see [multiple monitors](display.md). For text input in search fields, see [input methods](launcher.md).

```toml
[modules]
display = false
keyboard = false
```
