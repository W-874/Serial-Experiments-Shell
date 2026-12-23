# Environment variables

[简体中文](environment.zh-CN.md) · [Manual](../README.md) · [Autostart](../getting-started/autostart.md) · [Compositors](compositors.md) · [Troubleshooting](../getting-started/troubleshooting.md)

Most sessions set these variables for you. If SES works in a terminal but starts without workspaces or applications at login, compare the environment of the terminal and the user service. In sh, Bash, zsh or fish, run the following from the desktop.

```sh
printenv WAYLAND_DISPLAY XDG_CURRENT_DESKTOP NIRI_SOCKET
systemctl --user show-environment | grep -E '^(WAYLAND_DISPLAY|XDG_CURRENT_DESKTOP|NIRI_SOCKET)='
```

The second line applies to systemd user services. `NIRI_SOCKET` is specific to niri. Keep the full environment private. Restart SES after changing its startup environment.

## Display and desktop services

| Variable | Where it matters |
| --- | --- |
| `WAYLAND_DISPLAY` | Names the display and selects the [IPC directory](ipc.md). With no value supplied the client uses `wayland-0` |
| `XDG_RUNTIME_DIR` | An absolute per-user directory for sockets, including SES control and event sockets |
| `WAYLAND_SOCKET` | An inherited connection. [Clipboard history](../modules/clipboard.md) needs a separate connection to a named display |
| `NIRI_SOCKET` | Absolute niri IPC socket. Automatic selection checks that it exists and is a socket |
| `DBUS_SESSION_BUS_ADDRESS` | Tray, notifications, media players and application activation. Fallback socket is `$XDG_RUNTIME_DIR/bus` |
| `DBUS_SYSTEM_BUS_ADDRESS` | System services such as NetworkManager, BlueZ, UPower and logind. Fallback is `/run/dbus/system_bus_socket` |
| `PULSE_SERVER` | Can direct the PulseAudio client library to a different sound server. PipeWire needs PulseAudio compatibility |

SES accepts a single local `unix:` bus address. A remote address, a list of addresses or an autolaunch helper won't work. Changing the display in one terminal can send a command to a different instance.

## Files and applications

| Variable | Default or use |
| --- | --- |
| `HOME` | Base for per-user defaults, including `.config` and `.icons` |
| `XDG_CONFIG_HOME`, `XDG_CONFIG_DIRS` | `$HOME/.config`, then `/etc/xdg` for [configuration lookup](../configuration/README.md#file-locations) |
| `XDG_DATA_HOME`, `XDG_DATA_DIRS` | `$HOME/.local/share`, then `/usr/local/share:/usr/share` for applications and icons. Up to 64 distinct absolute directories |
| `XDG_STATE_HOME` | Defaults to `$HOME/.local/state`. With [launcher history](../modules/launcher.md) enabled, SES uses `ses/launcher.json` here |
| `XDG_CURRENT_DESKTOP` | Colon-separated desktop names for `OnlyShowIn` and `NotShowIn` in desktop entries |
| `LC_ALL`, `LC_MESSAGES`, `LANG` | First nonempty value in this order selects localized application names |
| `PATH` | Used to find programs, terminal emulators and `fc-match`. A session service can have a shorter search path than your terminal |
| `SES_SYSTEMD_RUN` | Absolute path to `systemd-run` for [application launches](nix.md#applications-launched-from-the-service). The supplied Nix units set it |

Use absolute XDG base directories and colon-separated directory lists. Preserve existing Nix profile and Flatpak exports when extending the search path. Changing the locale affects desktop entries. The built-in interface is in Chinese.

### Fonts

`SES_FONT`, `SES_CJK_FONT` and `SES_ICON_FONT` select font files when the corresponding family is still the default. An explicit file in [theme settings](themes.md) takes precedence. Otherwise SES asks `fc-match` for a family. Fontconfig also honors its own settings such as `FONTCONFIG_FILE` and `FONTCONFIG_PATH`.

A program launched in a transient systemd unit inherits selected display, input method, audio, XDG and locale variables. The [launcher](../../src/launcher/service.rs) removes `SES_SYSTEMD_RUN`, `WAYLAND_SOCKET`, `DESKTOP_STARTUP_ID` and `XDG_ACTIVATION_TOKEN` from those units.
