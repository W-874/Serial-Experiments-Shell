# Panels, calendar and control center

[简体中文](panels.zh-CN.md) · [Manual](../README.md) · [Modules](README.md) · [Bar](bar.md) · [Keyboard shortcuts](../integration/compositors.md)

Click the time for the **hub**, which brings together the calendar, media and recent notifications. Open the **control center** for device controls and shortcuts. Both work with the bar turned off.

## Open and close a panel

Run `ses open hub` to open the hub or `ses toggle hub` to use the same shortcut for opening and closing it. Repeating `open` on the same screen leaves the panel open. Opening another panel replaces it, even on a second monitor. Add `--output DP-1` to choose a [display](display.md) by name.

Click outside to dismiss most panels. Esc goes back one level or closes the top-level panel. `ses close` closes it from any level.

If a panel opened with the mouse has no keyboard focus yet, click inside it. Opening it from a shortcut requests focus immediately. In a list, use Tab and Shift+Tab or Up and Down to move, Home and End to jump, and Enter or Space to activate a control. With nothing selected, the first Enter moves focus to a control. Use the wheel or Page Up and Page Down for longer lists. The wheel over a slider changes its value. Over notifications it scrolls through history. The [launcher](launcher.md) has its own search keys.

## Hub

`ses open clock` and `ses open hub` open the same panel. Its switch is `modules.clock`. If you turn it off, you can still open each enabled section directly.

- The **calendar** shows the current month.
- The [player](media.md) appears when a player on the session bus has a track. Playback progress updates when the player reports its position.
- [Notification history](notifications.md) is off by default. When SES handles notifications, the hub shows up to two entries below a player or four without one. This section is absent in read-only mode.

The calendar sits beside the other sections when there are at least 720 logical pixels of width and stacks with them on a narrow display. With no player you may see an empty state. If calendar and media are both disabled and notifications are unavailable, the clock still tells time but the hub cannot open.

To let SES handle notifications without popup banners, merge the following into your configuration. History stays active with the hub closed. If another program already handles notifications, leave the module off to keep that arrangement.

```toml
version = 2
modules.notifications.enable = true
modules.notifications.popups = false
modules.notifications.historyLimit = 12
layout.center = ["clock"]
```

## Calendar

`ses toggle calendar` opens just the month view, handy when you're sharing a screen. Weeks start on Monday by default. Use `modules.calendar.weekStart = "sunday"` to change this. The current day is highlighted and the grid accommodates six weeks.

Click the arrows or press Left and Right to change months. When the media seek bar has focus, those keys seek instead. Click the year and month to return to today, or focus the heading with Tab and press Enter. Dates use the local system clock. The calendar has no event editor or account sync.

To keep the calendar on a shortcut without a clock button or hub, use this configuration.

```toml
version = 2
modules.clock.enable = false
modules.calendar.enable = true
```

## Control center

Click the control center or run `ses toggle control-center`. Omit `layout.control-center` to allow automatic collection of controls that do not fit on the bar. To choose the buttons yourself, list them in the order you want. `[]` clears the list. Explicitly disabled modules stay off. The button disappears if no actions are available. If you list `layout.right` explicitly, include `"control-center"` there or in another bar group to make the button visible. This example enables clipboard history. Remove `"clipboard"` to leave recording off.

```toml
version = 2
[layout]
right = ["audio", "network", "control-center"]
control-center = ["microphone", "brightness", "clipboard", "power-profiles"]
```

## Display and keyboard hints

Use your compositor to arrange monitors, manage workspaces and switch keyboard layouts.
