# 环境变量

[English](environment.md) · [手册首页](../README.zh-CN.md) · [自动启动](../getting-started/autostart.zh-CN.md) · [合成器](compositors.zh-CN.md) · [故障排查](../getting-started/troubleshooting.zh-CN.md)

这些变量通常由桌面会话设置。手动启动一切正常，登录时却看不到工作区或应用，可以对照终端和用户服务的环境。在桌面中打开 sh、Bash、zsh 或 fish 运行下面两行。

```sh
printenv WAYLAND_DISPLAY XDG_CURRENT_DESKTOP NIRI_SOCKET
systemctl --user show-environment | grep -E '^(WAYLAND_DISPLAY|XDG_CURRENT_DESKTOP|NIRI_SOCKET)='
```

第二行只适用于 systemd 用户服务。`NIRI_SOCKET` 只有 niri 需要。完整的环境变量中可能有私密信息，不要直接公开。启动环境改变后需要重启 SES。

## 显示和桌面服务

| 变量 | 用途 |
| --- | --- |
| `WAYLAND_DISPLAY` | 指定显示并选择 [IPC 目录](ipc.zh-CN.md)。未设置时客户端使用 `wayland-0` |
| `XDG_RUNTIME_DIR` | 每个用户独立的运行目录，必须是绝对路径。SES 的控制和事件套接字都在这里 |
| `WAYLAND_SOCKET` | 继承已有的 Wayland 连接。[剪贴板历史](../modules/clipboard.zh-CN.md)需要对有名称的显示另建连接 |
| `NIRI_SOCKET` | niri IPC 套接字的绝对路径。自动选择时会检查文件是否存在且类型为套接字 |
| `DBUS_SESSION_BUS_ADDRESS` | 托盘、通知、媒体播放器和应用激活。默认使用 `$XDG_RUNTIME_DIR/bus` |
| `DBUS_SYSTEM_BUS_ADDRESS` | NetworkManager、BlueZ、UPower 和 logind 等系统服务。默认使用 `/run/dbus/system_bus_socket` |
| `PULSE_SERVER` | 可让 PulseAudio 客户端库连接指定的音频服务。使用 PipeWire 时需要 PulseAudio 兼容服务 |

SES 只接受单个本地 `unix:` 总线地址，不支持远程地址、地址列表或自动启动脚本。只修改一个终端的显示名称，可能让命令连到另一个实例。

## 文件和应用

| 变量 | 默认值或用途 |
| --- | --- |
| `HOME` | 用户目录，`.config` 和 `.icons` 等默认路径都从这里开始 |
| `XDG_CONFIG_HOME`、`XDG_CONFIG_DIRS` | [查找配置](../configuration/README.zh-CN.md#配置文件位置)时默认先用 `$HOME/.config`，再用 `/etc/xdg` |
| `XDG_DATA_HOME`、`XDG_DATA_DIRS` | 应用和图标默认先查 `$HOME/.local/share`，再查 `/usr/local/share:/usr/share`。最多使用 64 个不同的绝对路径 |
| `XDG_STATE_HOME` | 默认是 `$HOME/.local/state`。开启[启动器历史](../modules/launcher.zh-CN.md)后会在这里使用 `ses/launcher.json` |
| `XDG_CURRENT_DESKTOP` | 以冒号分隔的桌面名称，用于匹配应用条目中的 `OnlyShowIn` 和 `NotShowIn` |
| `LC_ALL`、`LC_MESSAGES`、`LANG` | 依次取第一个非空值，选择应用名称的语言 |
| `PATH` | 查找应用、终端模拟器和 `fc-match`。登录服务的搜索路径可能比终端短 |
| `SES_SYSTEMD_RUN` | [启动应用](nix.zh-CN.md#从用户服务启动应用)所用 `systemd-run` 的绝对路径。项目提供的 Nix 服务会设置它 |

XDG 基础目录使用绝对路径，多个目录用冒号分隔。添加目录时保留已有的 Nix 用户环境和 Flatpak 导出路径。语言环境影响应用条目，SES 内置界面目前为中文。

### 字体

对应字体族仍为默认值时，`SES_FONT`、`SES_CJK_FONT` 和 `SES_ICON_FONT` 可以指定字体文件。[主题设置](themes.zh-CN.md)中明确指定的文件优先。其他情况下，SES 用 `fc-match` 匹配字体族。Fontconfig 还会读取自身的 `FONTCONFIG_FILE` 和 `FONTCONFIG_PATH` 等设置。

通过 systemd 临时服务启动的程序会继承部分显示、输入法、音频、XDG 和语言变量。[启动器](../../src/launcher/service.rs)会从这些服务中移除 `SES_SYSTEMD_RUN`、`WAYLAND_SOCKET`、`DESKTOP_STARTUP_ID` 和 `XDG_ACTIVATION_TOKEN`。
