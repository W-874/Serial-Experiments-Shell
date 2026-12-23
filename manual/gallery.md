# Gallery

[简体中文](gallery.zh-CN.md) · [Manual](README.md) · [Configuration examples](configuration/cookbook.md) · [All themes](integration/palettes.md)

## The bar on Sway

This is the default layout at 26 pixels. The calendar opens under the clock. On this desktop there's one workspace, no battery and no adjustable backlight.

![Default bar with a calendar and an empty area for the active window title](../assets/screenshots/live-calendar.png)

The [minimal configuration](../examples/configs/minimal.toml) keeps the workspace list, clock and audio. A laptop with a battery would show its charge here too.

![A single workspace on the left, time in the center and volume on the right](../assets/screenshots/live-minimal.png)

Here the [full layout](modules/bar.md) uses `height = 32` and `preset = "catppuccin-mocha"`.

![A taller bar with Catppuccin Mocha colors](../assets/screenshots/live-full.png)

Both displays use `tokyo-night`. The one on the right overrides the [bar settings](modules/display.md) to show just the time at the original height.

![Two outputs side by side, a full bar on the left and a clock on the right](../assets/screenshots/live-outputs.png)

## More layouts

The four views above use the system clock and real device readings in a separate, read-only Sway session. The [clock-only example](../examples/configs/clock.toml) below also uses system time. For the remaining examples we used sample data to avoid publishing personal information. The full bar uses Mock with a fixed clock, the panel shots use private services and sample applications, and the color previews are offline renders. See [image and font credits](../THIRD_PARTY_NOTICES.md).

![The time centered in an otherwise empty black bar](../assets/screenshots/clock.png)

The [full example](../examples/full.toml) shows where a window title, a second workspace and battery charge fit.

![Two workspaces and a window title to the left of the clock, with device and session controls on the right](../assets/screenshots/full-bar.png)

## Launcher and input methods

A notification and a volume indicator can appear while you type in the [launcher](modules/launcher.md). The [daily configuration](../examples/daily.toml) puts volume changes at the bottom of the screen.

![Launcher at left, notification at top right and volume at the bottom](../assets/screenshots/desktop.png)

The underlined pinyin is still being composed. Results change when the input method commits the character.

| Typing `lan` | After choosing `蓝` |
| --- | --- |
| ![An underlined search term above five apps](../assets/screenshots/ime-preedit.png) | ![Two matching applications, 蓝图 and 蓝天笔记](../assets/screenshots/ime-commit.png) |

## System controls

This [control center](modules/panels.md) pins the microphone, clipboard and lock buttons. The dimmed lock is unavailable in this session.

![Pinned controls including a dim lock](../assets/screenshots/controls.png)

The [audio panel](modules/audio.md) has separate sliders for the output and each playing application.

![Second output and microphone selected, with output at 38% and Studio at 22%](../assets/screenshots/audio.png)

Two [Wi-Fi networks](modules/radios.md) have the same name. The padlock identifies the secured one.

![Two Studio networks, one secured and one open, and a third secured network](../assets/screenshots/network.png)

Check marks identify connected Bluetooth devices. The keyboard and headphones also report their battery levels.

![Keyboard at 62%, headphones at 79% and a disconnected phone](../assets/screenshots/bluetooth.png)

[Power profiles](modules/power.md) appear below the charge level when enabled and available.

![Battery charging at 66% and Balanced selected between Power Saver and Performance](../assets/screenshots/battery.png)

## Calendar and notifications

Click the clock to see [playback controls](modules/media.md), recent notifications and the calendar together.

![Player above a notification on the left, month view on the right](../assets/screenshots/media.png)

Applications can offer actions in a [notification](modules/notifications.md).

![A completed download with a View button and a close button](../assets/screenshots/notification.png)

## Tray, clipboard and volume

A [system tray](modules/tray.md) menu comes from the application. Its contents can change while it's open.

![A More submenu, a checked notifications option and an unavailable item](../assets/screenshots/tray.png)

Search [clipboard history](modules/clipboard.md) from the box above the list. The same panel has controls to pause collection and clear the list.

![Clipboard search with a selected note about photos](../assets/screenshots/clipboard.png)

This [volume indicator](modules/display.md) appears just below the bar.

![Speaker and segmented meter showing 63%](../assets/screenshots/osd.png)

## Dark and light themes

The same panel in the default `ses` colors and `catppuccin-latte`.

![Black panels, light text and blue highlights](../assets/screenshots/themes/ses.png)

![Pale panels, dark text and purple highlights](../assets/screenshots/themes/catppuccin-latte.png)

[Compare all ten presets](integration/palettes.md) · [Customize and export colors](integration/themes.md)
