# Use SES alongside Waybar, DMS or Noctalia

[简体中文](migration.zh-CN.md) · [Manual](../README.md) · [Quick start](tutorial.md) · [Autostart](autostart.md) · [Privacy](../security.md)

You can keep your current shell while trying SES. A good first step is to bind a single panel to a spare key. Keep your original startup configuration so you can switch back.

## Keep Waybar and add a volume panel

If you started the read-only trial with `panels.toml`, run `ses quit` first.

In `~/.config/ses/config.toml`, turn off the SES bar. If you already have a `[layout]` table, add or change the `enable` line there.

```toml
version = 2
modules.audio.enable = true
layout.enable = false
```

A per-screen `enable = true` under `[outputs."DP-1".layout]` overrides this setting on that screen. To keep using a separate file, pass `--config` with its absolute path to `ses daemon` at startup and omit `--read-only` to allow volume changes.

With this file, Waybar keeps its tray and your notification server keeps receiving notifications. Start `ses daemon`. From another terminal run `ses toggle audio`. The same command opens and closes the panel.

For niri, put the startup line at the top level of `~/.config/niri/config.kdl` and the binding inside your existing `binds` block. Pick an unused key and leave Waybar’s startup line alone. Omit `spawn-at-startup` if you use a [user service](autostart.md).

```kdl
spawn-at-startup "ses" "daemon"

binds {
    Mod+A repeat=false { spawn "ses" "toggle" "audio"; }
}
```

In Sway you can use the corresponding lines in `~/.config/sway/config`.

```sway
exec ses daemon
bindsym --no-repeat Mod4+a exec ses toggle audio
```

You can also put `"on-click": "ses toggle audio"` in the Waybar module you use for volume. Keep the SES daemon running. For a trial without device changes, see the [read-only example](tutorial.md#keep-waybar). A read-only flag on the command line stays in effect until you restart SES.

## Replace the bar

Remove Waybar’s startup command when you are ready to switch. Two bars can both reserve space at the top of each screen. Disable any corresponding service in the tool that started it. Replace the previous example with a layout like this one.

```toml
version = 2
layout.left = ["workspaces", "window-title"]
layout.center = ["clock"]
layout.right = ["audio", "network", "battery", "control-center"]
```

SES reads TOML. Recreate your Waybar layout by choosing [module IDs](../modules/README.md) and [colors](../integration/themes.md). There is no JSONC or CSS importer. Keep custom scripts and menus as separate programs.

| In Waybar | In SES |
| --- | --- |
| Workspaces and focused window | `workspaces` and `window-title` on the left, subject to [compositor support](../integration/compositors.md) |
| Clock and calendar | `clock` in the center. `ses toggle hub` also opens media and notifications when available. |
| Sound, backlight, Wi-Fi, battery | `audio`, `brightness`, `network`, `battery` on the right. Keep your external monitor brightness tool. |
| Tray | Enable `modules.tray` and add `"tray"` to `layout.right`. |
| Menus | Bind `ses toggle control-center` or a particular panel to a key. |

Add a button to `layout.control-center` to keep it there. Use `modules.audio.enable = false` to turn off the whole audio panel. The [coexistence example](../../examples/configs/coexist.toml) leaves background services and the launcher to other programs.

## Keep selected parts of DMS or Noctalia

For a launcher shortcut without a second bar or launch history, use this file and bind `ses toggle launcher`.

```toml
version = 2
modules.launcher.history = false
layout.enable = false
```

The [media-only layout](../../examples/media.toml) opens playback controls with `ses toggle media`. Your player continues to supply the track and handle playback.

Before retiring the rest of your old shell, find out which parts of it provide screen locking, idle handling, password storage, authentication prompts or an input method. Keep your compositor rules, monitor settings and a direct shortcut to a working locker. SES can [request a lock](../modules/session.md) through logind, but it cannot secure the screen on its own.

## Move background services when you need them

All of the following are off in a fresh SES configuration. If you reuse a larger example, [hiding the bar](../modules/bar.md) leaves these settings intact.

- **Notifications.** Stop the previous notification server and remove any automatic restart before setting `modules.notifications.enable = true`. SES waits for the bus name and can take over later if the other server exits. [History](../modules/notifications.md) starts with the next notification.
- **System tray.** A watcher tracks apps and a host displays them. SES can share a watcher or provide one. Two visible hosts can show the same icons. [Legacy XEmbed apps](../modules/tray.md) need a bridge.
- **Clipboard**. Open the picker with `ses open clipboard`. If recording is active, press F2 in the picker. Check for “隐私模式 · 已暂停记录” before copying a secret. Pressing F2 while paused resumes recording. SES skips the current selection when reconnecting. Press F3 or click the trash button, then confirm with Enter or click Confirm to clear every entry. Escape cancels.
- **Wallpaper and on-screen indicators.** Choose one wallpaper provider per output. Disable duplicate overlays and keep a single binding per hardware key so a volume press changes the level only once. See [displays and OSD](../modules/display.md).

A nested compositor may share the session bus, user services and launcher history with your main desktop. For fully independent notification or tray ownership, use a separate account and login.

## Switch back

Restore Waybar’s original `on-click` command and any compositor shortcuts or `include` lines you changed. Reload both configurations.

Run `ses quit` or `systemctl --user stop ses.service`, depending on how you started SES. Remove its autostart entry, restore the old one and restart the tools you stopped. If you use Nix, you can [restore a previous generation](../integration/nix.md). Check your lock shortcut after switching shells.
