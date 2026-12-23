# SES gallery

[简体中文](gallery.zh-CN.md) · [Manual](README.md) · [Installation](getting-started/README.md) · [Modules](modules/README.md)

These screenshots show SES running on [isolated Sway displays](../scripts/headless.py) with a solid background. Device readings, network names, apps, notifications and clipboard entries are synthetic. The full bar uses `--mock`. The other live views use the native backend with private services or virtual devices where needed. The palette previews are offline renders.

See the [third-party notices](../THIRD_PARTY_NOTICES.md) for font and icon credits, including the NixOS logo used for the launcher.

[Bars](#two-bar-layouts) · [Daily desktop](#daily-desktop) · [Chinese input](#chinese-input-in-the-launcher) · [Controls](#control-center) · [Wi-Fi and Bluetooth](#wi-fi-and-bluetooth) · [Media](#media-history-and-calendar) · [Clipboard](#clipboard-history) · [Palettes](#palette-comparison)

## Two bar layouts

The [clock example](../examples/configs/clock.toml) leaves the sides empty. The time comes from the system clock.

![A black bar with just the time centered above a blue-gray background](../assets/screenshots/clock.png)

The [full bar](../examples/full.toml) adds the launcher, workspaces, window title, device indicators and session controls. Here the mock backend supplies the two workspaces, title and device values. The clock is fixed.

![Two workspace indicators and the title Desktop on the left, time in the middle and Bluetooth, Wi-Fi, audio, brightness, battery, control center and power on the right](../assets/screenshots/full-bar.png)

See [bar layout and desktop information](modules/bar.md) for the compositor support needed to show your own workspaces and window titles.

## Daily desktop

The [daily configuration](../examples/daily.toml) enables the tray, notifications, clipboard history and wallpaper. The [isolated desktop session](../scripts/desktop/test_daily.py) keeps the launcher focused while a notification offers an action and a volume change appears at the bottom.

![Launcher with Calendar, Files, Notes and Viewer on the left, file delivery notification on the right and volume at 42% below](../assets/screenshots/desktop.png)

## Chinese input in the launcher

The [launcher](modules/launcher.md) underlines the pinyin while a [scripted Wayland input method](../examples/test-ime.rs) is composing a character. All five apps stay visible until the input method commits `蓝`. Read-only mode allows searching but prevents launching an app.

| Composing `lan` | Committed `蓝` |
| --- | --- |
| ![Underlined pinyin lan above all five application entries](../assets/screenshots/ime-preedit.png) | ![The committed character 蓝 filters the list to 蓝图 and 蓝天笔记](../assets/screenshots/ime-commit.png) |

## Control center

The [control center](modules/panels.md) in the daily configuration pins the microphone, clipboard and lock controls. Lock is unavailable in this session.

![A row with microphone and clipboard controls and a dimmed lock icon](../assets/screenshots/controls.png)

## Audio and microphone

A private PulseAudio server supplies two outputs, two microphones and a playback stream. The [audio panel](modules/audio.md) shows the stream and output volumes separately.

![Audio panel with the second output and microphone selected, output at 38% and the Studio stream at 22%](../assets/screenshots/audio.png)

## Wi-Fi and Bluetooth

The [network and Bluetooth panels](modules/radios.md) use [simulated NetworkManager and BlueZ services](../scripts/devices/test_radios.py) on a private bus. The two Studio rows show how an open network and a secured network can share a name.

![Wi-Fi panel with a locked Studio network at 70%, an open Studio network at 91% and a third secured network at 65%](../assets/screenshots/network.png)

Check marks identify the connected Bluetooth devices. Here both report a battery level. No physical device was paired for this capture.

![Bluetooth panel with a connected keyboard at 62% battery, connected headphones at 79% and a disconnected phone](../assets/screenshots/bluetooth.png)

## Battery and power profiles

[Power profiles](modules/power.md) appear below the battery status when enabled and available.

![Battery charging at 66% with Balanced selected between Power Saver and Performance](../assets/screenshots/battery.png)

## Media, history and calendar

Click the clock to see the [media player](modules/media.md) alongside the calendar and notification history. The example player supplies synthetic track information over MPRIS.

![Hub with playback controls and a progress bar above one notification on the left and a monthly calendar on the right](../assets/screenshots/media.png)

## Tray menu

The [tray](modules/tray.md) displays the menu supplied by the application.

![Tray menu with a More submenu, a checked notifications option and an unavailable item](../assets/screenshots/tray.png)

## Notifications

An application can include an action in a [notification popup](modules/notifications.md).

![Download complete notification in the upper right with a View action and a close button](../assets/screenshots/notification.png)

## Clipboard history

The [clipboard panel](modules/clipboard.md) shows one example note copied inside the isolated session.

![Clipboard search field, privacy and clear controls, and a selected example note about organizing photos](../assets/screenshots/clipboard.png)

## Volume indicator

The [on-screen display](modules/display.md) appears near the top in this configuration. The daily desktop above places it near the bottom.

![Volume indicator centered below the bar with a speaker icon, a segmented meter and 63%](../assets/screenshots/osd.png)

## Palette comparison

SES rendered the same mock hub twice on a 960 × 352 canvas with a fixed clock. Compare the default `ses` preset with `catppuccin-latte`.

![Default SES palette with black panels, light text and blue highlights](../assets/screenshots/themes/ses.png)

![Catppuccin Latte palette with pale panels, dark text and purple highlights](../assets/screenshots/themes/catppuccin-latte.png)

[Browse all ten palettes](integration/palettes.md) or [customize and export colors](integration/themes.md).
