# 故障排查

[English](troubleshooting.md) · [安装](README.zh-CN.md) · [配置](../configuration/README.zh-CN.md) · [CLI](../integration/cli.zh-CN.md)

使用启动 SES 的用户，在同一 Wayland 显示中执行检查。把 `ses` 换成构建出的可执行文件路径即可。`wayland-info`、`busctl`、`fc-match` 和 `pactl` 等是可选的诊断工具。缺少工具本身不能说明功能不可用。

先运行 `ses stats`，对照症状检查 `outputs`、`panel` 和 `services`。服务按需运行，空闲时可能没有当前读数。可用 `ses get battery --json` 等命令请求具体主题。即使命令成功，也要查看返回的 `status`。已关闭的模块还可能直接拒绝请求。

**保护诊断数据。** 分享错误前，移除用户名、路径、网络名、设备名、地址、令牌、窗口标题、通知正文和剪贴板数据。请用虚构数据组成最小示例。避免公开完整日志、环境变量或工作会话截图。

## 启动与配置

### 构建时找不到库

检查 `rustc --version` 和 `pkg-config --modversion xkbcommon dbus-1 libpulse`。升级到 Rust 1.92 或更高版本并安装目标架构缺少的开发文件，或进入 `nix develop`。重试 `cargo build --release --locked`。即使关闭所有模块，仍需链接音频和 D-Bus 库。

### Wayland 连接失败

在图形会话内运行 `printenv WAYLAND_DISPLAY XDG_RUNTIME_DIR` 和 `wayland-info`。会话外的终端或环境变量过期的管理器可能指向不可用的套接字。请从目标合成器内的终端启动 SES。避免猜测套接字名称或修改权限。离线使用可试 `ses render hub --out hub.png`。

### 合成器缺少必要协议

```sh
wayland-info | grep -E 'wl_compositor|wl_shm|zwlr_layer_shell_v1|wl_output'
```

核对全局接口的准确名称。缺少 layer-shell 时，即使模拟模式的守护进程也无法绘制。请选择[兼容的会话](../integration/compositors.zh-CN.md)或使用离线渲染。更改桌面适配器无法补齐图层协议。

### CLI 无法连接或提示 SES 已在运行

对照两个终端中的 `printenv WAYLAND_DISPLAY XDG_RUNTIME_DIR`。启动第二个守护进程前先运行 `ses stats`。失败时检查第一个终端中的启动错误。托管实例可用 `systemctl --user status ses.service` 检查。每个显示只运行一个实例，并使用匹配版本的 CLI。SES 要求运行时子目录归当前用户所有且私有（0700）。切勿删除活跃套接字或共享该目录。合成器已重启时，请在新会话中启动 SES。

### 启动后没有顶栏

用 `ses stats` 检查是否存在输出及其 `bar` 是否有尺寸。独立面板配置主动关闭了顶栏。可试 `ses open audio`。若需要显示顶栏，检查 `bar.enable`、对应输出的 `enable`、模块开关和区域数组。按名称配置的输出可覆盖全局设置。没有电池的机器可能隐藏电池入口。

### 面板打不开

运行 `ses --help`，再试 `ses open hub`。检查是否出现 `invalid-panel`、`disabled`、`unavailable`、`no-output` 或 `output-unavailable`。核对面板名称并尝试省去 `--output`。空的信息中心至少需要日历、媒体或通知中的一项。托盘和剪贴板需要原生可写模式。单独关闭顶栏仍能使用面板。重复执行 `toggle` 会关闭同一面板。

### 修改配置未生效

按 XDG 路径查找时运行 `ses check-config`，指定路径时将 `ses check-config --config examples/daily.toml` 换为实际文件。修正报错行和字段，执行 `ses reload` 并检查 `ses stats` 的 `reloads` 和 `rejected`。SES 重载启动时选定的路径。在其他路径新建更高优先级的文件后要重启。可通过 `systemctl --user cat ses.service` 检查是否显式指定了路径。受管理的文件应从源头修改。命令行 `--read-only` 持续到退出。

### 多显示器焦点错误或画面模糊

```sh
ses stats
wayland-info | grep -E 'wl_output|xdg_output|fractional_scale|viewporter|ext_workspace|foreign_toplevel'
```

测试 `ses open audio --output DP-1` 时换成 `outputs` 中的实际名称并核对大小写。检查 `panelOutput`、`compositor` 和图层的 `scale120`（150 表示 1.25 倍）。无法确认焦点时，面板可能显示在首个已知输出上。分数缩放依赖合成器支持。布局和缩放需在合成器中恢复。缺少工作区或窗口标题协议可能只使相应入口为空。使用 niri 时，检查 `printenv NIRI_SOCKET` 是否对应当前会话。

### 壁纸未更新或只显示纯色

将 `ses check-config --config examples/daily.toml` 中的路径换成自己的配置，完成检查后运行 `ses reload`。解码完成后检查 `ses stats` 中的 `wallpaper`。查看 `modules.wallpaper`、输出覆盖和图片模式。`solid` 会忽略图片。使用本地 PNG 或 JPEG，路径可相对于配置文件，也可为绝对路径。避免给同一输出分配另一个壁纸程序。解码失败可能保留旧图。

## 字体、输入与应用

### 字体缺失或出现乱码

```sh
fc-match 'JetBrains Mono'
fc-match 'Noto Sans CJK SC'
fc-match 'Source Han Sans SC'
```

检查实际匹配的字体族。安装支持目标字符的字体，再设置 `theme.font` 和 `theme.cjkFont`。有效的字体绝对路径可以绕过 Fontconfig。显式路径错误可能阻止启动。原地替换字体后重启。配置校验本身不会加载字体。无法保证覆盖所有 Emoji。

### 图标不显示

对照 `fc-match 'JetBrainsMono Nerd Font'` 和 `theme.iconFont`，运行 `ses render hub --no-icons --out labels.png` 查看标签回退。使用准确的 Nerd Font 字体族名或可读的字体文件，并移除启动参数中的 `--no-icons`。应用与托盘图标还依赖桌面项、本地图标主题或应用提供的位图。远程图片和不支持的 SVG 资源会被跳过。

### 中文输入不可用

```sh
wayland-info | grep zwp_text_input_manager_v3
fcitx5-remote
ses open launcher
```

第二项用于 Fcitx5。检查键盘焦点、Wayland 输入法前端和 Rime 方案。请使用启用了 `modules.launcher = true` 的原生启动器，只读模式也能测试。模拟启动器仅作占位。候选上屏时才提交检索词。SES 不在凭据页启用该协议，也不向输入法提供剪贴板搜索上下文。缺少 text-input-v3 时仍可使用普通键盘输入。

### 找不到应用或启动失败

运行 `ses open launcher`、`ses stats` 和 `printenv XDG_DATA_HOME XDG_DATA_DIRS XDG_CURRENT_DESKTOP`。检查桌面项的可见性、所有权、可执行文件和工作目录。终端应用可用 `command -v foot` 检查，或配置可用的终端参数前缀。只读模式可搜索，但拒绝启动。D-Bus 激活失败时不会改用 Exec 重试。

由用户服务直接启动应用需要 systemd 254 或更新版本。检查 `systemd-run --version`、 `command -v systemd-run`、`systemd-run --help` 和 `systemctl --user status ses.service`。确认单元使用可信工具的绝对路径，工具和管理器支持临时用户服务、`--expand-environment=no` 和 `ExitType=cgroup`。托管启动失败后不会在 SES 服务内重试。没有 systemd 用户服务时，SES 可直接在独立进程组创建应用。若外部管理器终止整个 cgroup，仍可能一并结束这些子进程。

## 设备与桌面服务

### Wi-Fi 不可用

检查 `ses get network` 和 `busctl --system list | grep org.freedesktop.NetworkManager`。核对网卡、无线开关、NetworkManager、认证代理、`modules.network` 以及只读模式。排查时保留可用连接。企业认证、隐藏网络和 VPN 编辑请使用系统网络工具。新建的临时连接在断开后不保留。

### 蓝牙仅显示链路或找不到设备

运行 `ses get bluetooth` 和 `busctl --system list | grep org.bluez`。检查 BlueZ、适配器电源、权限和配对代理。SES 使用一个适配器。已配对且有无线链路的设备可能仍在解析服务。等发现过程结束后再查看设备详情，按需重试连接。耳机还应核对所选音频输出。避免把删除可用配对当作排错步骤。

### 音量、麦克风或媒体控制失效

尝试 `ses get audio`、`ses get microphone` 和 `pactl info`。确保用户会话有 PulseAudio 或 PipeWire 的 Pulse 兼容服务，再从 `ses open audio` 检查默认设备。查看音量上限和只读模式。播放控制用 `ses get media` 检查。只提供当前播放器公布的 MPRIS 操作。不显示远程封面是预期行为。

### 亮度、电池或电源模式缺失

运行 `ls /sys/class/backlight`、`ses get brightness`、`ses get battery` 和 `ses get power-profiles`。检查内屏背光、logind 权限、UPower 和电源模式服务。显式启用 `modules.power-profiles`。外接显示器 DDC 调节需用其他工具。

### 收不到通知或提示重复

检查 `ses get notifications` 和 `busctl --user list | grep org.freedesktop.Notifications`。核对当前所有者、`modules.notifications`、`notifications.popups` 和勿扰模式。其他服务占用名称时 SES 会等待。只保留一个所有者。只有原发送连接可以替换活动通知。仅文字相同不会触发替换。无法导入外部历史。

### 托盘为空或图标重复

检查 `ses get tray` 和 `busctl --user list | grep StatusNotifierWatcher`。启用模块并在顶栏加入 `"tray"`，使用原生可写模式。对比 `trayVisible` 和项目总数，展开折叠箭头。SES 可使用已有 watcher。每个预期位置只保留一个可见显示端。被动项目会隐藏，XEmbed 需要桥接工具。

### 剪贴板历史为空

```sh
ses stats
wayland-info | grep data_control_manager
```

查看 `clipboard` 对象的状态、监听与隐私开关。需要显式启用、具名 Wayland 显示和 ext 或 wlr 数据控制协议。开始或恢复监听时会跳过当前选择。启用后仅用新复制的无害短句测试。敏感标记、短数字、格式不支持或数据过大均可能触发过滤。重启或捕获连接中断会清空内存。没有协议就无法捕获。

### 锁屏器不可用

在图形登录中检查 `ses get session` 和 `loginctl show-session self -p Active -p LockedHint`。核对 logind、`modules.lock`、会话归属以及可信外部锁屏器是否监听锁定请求。状态提示或请求成功无法证明屏幕受到保护。在可恢复的会话中验证解锁和唤醒前，请保留原锁屏器。

## 主题与部署

### 主题导出失败

```sh
ses theme list
ses theme check --config examples/daily.toml
ses theme export --preset ses --format css
```

将示例换成自己的配置。检查预设拼写、对比度、`#RRGGBB` 颜色与[模板键名](../integration/themes.zh-CN.md)。在 `--preset` 和 `--config` 之间、`--format` 和 `--template` 之间分别只选其一。结果写到标准输出。覆盖可用文件前先验证。

### 用户服务启动失败或被跳过

```sh
systemctl --user status ses.service
systemctl --user is-active graphical-session.target
systemctl --user show-environment | grep -E '^(WAYLAND_DISPLAY|NIRI_SOCKET)='
journalctl --user -u ses.service -b -n 30
```

检查所选会话目标、SES 路径、字体路径，以及管理器是否在启动前收到显示环境。移除重复的自启动项。已有用户配置时，NixOS 服务会让位。此时使用 Home Manager 单元或手动启动。合成器不启动会话目标时，改用它的自启动命令。

### Nix 求值或模块校验失败

在源码目录分别运行 `nix flake show .`、`nix build .#default` 和 `nix flake check --show-trace`。检查 flake 支持、锁定输入的可访问性、目标系统及[模块导入](../integration/nix.zh-CN.md)。通过 TOML 解析器检查配置，并确认素材文件包含在 flake 源中。软件包构建成功无法验证独立的主机配置。激活前先单独构建该配置。
