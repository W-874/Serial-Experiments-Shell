# 故障排查

[English](troubleshooting.md) · [手册首页](../README.zh-CN.md) · [安装](README.zh-CN.md) · [配置手册](../configuration/README.zh-CN.md) · [命令参考](../integration/cli.zh-CN.md)

[启动](#启动) · [布局](#顶栏和面板) · [配置](#配置) · [应用](#文字和应用) · [设备](#设备) · [桌面服务](#桌面服务) · [显示器](#显示器) · [Nix 和构建](#安装与升级)

在当前桌面会话中打开终端。本页命令适用于 sh、Bash、zsh 和 fish。`pactl`、`wayland-info` 等辅助工具只在排查相应问题时用到。

## 启动

### 运行后只打印帮助

启动命令是 `ses daemon`。如果它也退出，先看终端里的第一条错误。配置或图片有问题时，可以运行 `ses check-config`。启动时指定过 `--config FILE`，检查时也带上它。

### 连不上 Wayland

从图形会话里启动。纯文本控制台或 SSH 会话可能没有可用的显示。用 `printenv WAYLAND_DISPLAY XDG_RUNTIME_DIR` 查看显示名称和运行目录。`wayland-info` 需要列出 `wl_compositor`、`wl_shm` 和 `zwlr_layer_shell_v1`。缺少 layer-shell 时切换数据来源也没用，见[合成器支持](../integration/compositors.zh-CN.md)。

### 提示已有实例在运行

运行 `ses stats`，有回复就可以直接使用现有实例。检查合成器启动项和 `systemctl --user status ses.service` 是否重复。每个显示只保留[一种启动方式](autostart.zh-CN.md)，无需删除套接字目录。

### 命令连不上守护进程

使用同一登录用户、相同的显示名称和绝对运行目录。装过多个版本时对照 `command -v ses` 和 `ses --version`。私有 [IPC 目录](../integration/ipc.zh-CN.md)必须归当前用户所有，并且只允许本人访问。

### 登录时服务没有启动

手动启动正常时，检查[用户服务的环境](../integration/environment.zh-CN.md)和会话启动的目标。用户已有 SES 配置时，NixOS 系统提供的服务会跳过。`systemctl --user cat ses.service` 能看到实际命令，`journalctl --user -u ses.service -b -n 50` 能查看最近的启动错误。

## 顶栏和面板

### 没有顶栏或顶栏是空的

试试 `ses open audio`。能看到面板时，看看有没有 `bar.enable = false` 或单屏覆盖。只用面板的配置会隐藏顶栏。可以先把 `"clock"` 放进 `bar.center` 并检查 `modules.clock`。没有相应硬件时，设备按钮可能不出现。

### 顶栏出现了两次

检查启动项里有没有 Waybar、swaybar 或其他桌面 Shell。想保留原来的顶栏，可以在 SES 的 `[bar]` 中设置 `enable = false`。共用服务见[迁移指南](migration.zh-CN.md)。

### 快捷键没有反应

在终端直接运行对应命令。如果有效，在[快捷键配置](../integration/compositors.zh-CN.md)中使用完整的程序路径，检查按键冲突。niri 的每个参数分别加引号。想用同一个键开关面板时用 `toggle`。

如果按空格触发了 SES 的按钮，先按 Esc 关闭面板，再试一次快捷键。面板获得键盘焦点后，在普通按钮上按空格和按 Enter 一样会执行操作。

### 面板打不开或无法用键盘操作

检查[面板名](../integration/cli.zh-CN.md)、模块开关和目标屏幕。部分面板需要硬件或对应服务。面板已显示但无法输入时，查看 `ses stats` 中的 `keyboardFocus`。键盘焦点由合成器分配。按 Esc 关闭。

### 看不到工作区或窗口标题

检查 `bar.left` 和模块开关。niri 下的用户服务需要拿到当前的 `NIRI_SOCKET`。其他合成器缺少工作区分组或活动窗口信息时，相关位置可能为空。[切换工作区](../integration/compositors.zh-CN.md)还需要协议支持激活操作，并允许写入。

## 配置

### 修改配置没有生效

看 `ses check-config` 输出的路径。启动时指定的文件优先，用户和系统文件不会合并。SES 监听启动时选中的文件，换路径后要重启。如果配置由 [Nix](../integration/nix.zh-CN.md) 管理，先修改 Nix 源文件并重新应用配置，再运行 `ses reload`。

### 保存后还是原来的设置

运行 `ses reload` 查看重载错误。常见原因有重复的表、字段拼错、颜色对比度不够和引用文件不存在。发生错误时会保留原设置。只替换了图片也需要手动重载。原地替换字体可能要重启。

### 导出的配色不对

给 `ses theme export` 加上 `--config FILE`，否则即使 SES 正在运行也会使用内置配色。`[theme]` 里直接写的颜色优先。模板报错时检查拼写、花括号和 64 KiB 大小限制。见[导出配色](../integration/themes.zh-CN.md)。

## 文字和应用

### 中文显示为方框，或提示无法加载字体

安装正文字体和 CJK 字体。运行 `fc-match 'Noto Sans CJK SC'` 查看实际匹配结果。`theme.cjkFont` 可以填已安装的字体族或绝对路径。如果用户服务找不到 `fc-match`，检查它的 `PATH` 和 Fontconfig 设置。

### 搜索框里不能输入中文

先试试英文字母。启动器和剪贴板中的输入法需要 `zwp_text_input_manager_v3`，也需要合成器接入输入法。更换字体无法启动输入法。

### 图标变成了短文字

内置符号用 `fc-match` 检查 `theme.iconFont`。应用图标使用本地 GTK 图标主题。见[字体和图标](../integration/themes.zh-CN.md)。如果是托盘里出现单个字母，见[托盘图标](#托盘图标变成字母小点或重复出现)。

### 找不到应用或无法启动

检查应用的桌面条目、`TryExec`、桌面可见性、`XDG_DATA_DIRS` 和 `PATH`。只读模式只能搜索。终端条目需要可用的 `launcher.terminal`。由用户服务启动时还要检查 `systemd-run` 和用户服务管理器。见[应用启动器](../modules/launcher.zh-CN.md)。

## 设备

已启用的服务可能一直空闲，直到面板或命令需要它。可以用 `ses get audio` 这样的命令请求一次读数。没有读数和数值为零含义不同。

### 音量面板没有设备或数值不对

运行 `pactl info` 和 `pactl list short sinks`。使用 PipeWire 需要其 PulseAudio 兼容服务。对照[音频面板](../modules/audio.zh-CN.md)里的默认输出和各个应用。SES 显示音量最高的声道。静音、只读模式和 `services.volumeLimit` 都会影响调节。

### 找不到麦克风或静音状态不对

`pactl list short sources` 包含播放监听源，SES 会略过这些源。对照 `ses get microphone` 和 `pactl get-source-mute @DEFAULT_SOURCE@`。硬件开关和应用静音各自独立，`micOn` 无法说明是否正在录音。

### 没有媒体控制或封面

在同一会话中启动启用了 MPRIS 的播放器。`ses get media` 能看到播放器数量、曲目信息和拖动进度支持情况。播放器可能没有提供全部信息。SES 不下载远程封面，可以用 `theme.mediaCover` 指定本地 PNG。

### 看不到无线网络

SES 需要 NetworkManager 和已开启的无线网卡。有线联网时 Wi-Fi 仍可能是关闭的。检查 `ses get network` 和系统认证代理。企业网络使用系统网络工具管理。排查时可以保留当前连接。

### 蓝牙连不上，或耳机已连接却没声音

检查 BlueZ、适配器电源和配对代理。SES 使用一个适配器。`ses get bluetooth` 反映连接情况。等待服务发现完成后，在 `ses open audio` 里找耳机。[蓝牙配对](../modules/radios.zh-CN.md)和音频输出选择是两件事。

### 电池或电源模式没有出现

没有系统电池的台式机可以不显示电池按钮。笔记本上检查 UPower 和 `ses get battery`。有电量也可能没有剩余时间或健康度。[电源模式](../modules/power.zh-CN.md)还需要 `modules.power-profiles = true` 和兼容服务。

### 没有亮度选项或调不动亮度

先看 `ls /sys/class/backlight`。没有 Linux 背光设备时，亮度按钮可能不会显示。SES 不通过 DDC/CI 调节外接显示器。有背光设备时对照 `ses get brightness` 和 `loginctl show-session auto -p Active`。调节需要允许写入，并得到 logind 授权。

## 桌面服务

### 托盘图标变成字母、小点或重复出现

`modules.tray = true` 启动托盘，顶栏列表里的 `"tray"` 决定位置。字母或小点表示应用已注册，但图标缺失或未被接受。对照 `ses get tray` 里的 `count` 和 `icons`。当前版本无法加载只提供 512 × 512 位图的图标，也不接受指向应用缓存目录的 PNG 路径。两个托盘宿主可能重复显示。见[托盘限制](../modules/tray.zh-CN.md)。

### 收不到通知，或通知重复出现

由 SES 处理通知时才开启 `modules.notifications`。检查勿扰模式、`ses get notifications` 和 `busctl --user status org.freedesktop.Notifications`。已有服务占用总线名称时 SES 会等待。应用本身也可能另外显示弹窗。

### 剪贴板历史一直为空

开启 `modules.clipboard`，查看隐私模式，再复制一段新的普通文字。[剪贴板历史](../modules/clipboard.zh-CN.md)会略过已有内容，也可能过滤新条目。需要有名称的显示、data-control 协议和允许写入的会话。监听状态见 `ses stats` 的 `clipboard.listening`。

### 屏幕没有锁定

`ses open lock` 打开确认页。会话仍需要可信的外部锁屏程序响应 logind。保留直接锁屏的快捷键。见[会话操作](../modules/session.zh-CN.md)。

## 显示器

### 壁纸没出现或只有黑色背景

开启 `modules.wallpaper`，把 `wallpaper.mode` 改为 `"fill"` 等图片模式。默认的 `"solid"` 会忽略图片。查看[图片路径和单屏规则](../modules/display.zh-CN.md)，再运行 `ses check-config`。[Nix](../integration/nix.zh-CN.md#图片文件) 中的相对路径字符串会从生成的 TOML 旁边查找。其他壁纸程序也可能盖住同一屏幕。

### 面板跑到了另一块屏幕，或画面模糊

用 `ses stats` 查看 `outputs[].name` 和 `panelOutput`。把 `ses open audio --output DP-1` 中的名称换成已连接的屏幕。临时的 `wl-ID` 可能改变。分数缩放需要同时具备视口和分数缩放协议。`scale120` 的说明见[显示器设置](../modules/display.zh-CN.md)。

### 从睡眠恢复后读数没更新

给显示器和服务一点重连时间。重新打开受影响的面板，或直接查询对应主题。如果合成器重启过，在新的会话中重新启动 SES。重启前留意剪贴板和通知历史只在内存中保存。

## 安装与升级

### 编译时找不到库

在源码目录里运行 `rustc --version` 和 `pkg-config --modversion xkbcommon dbus-1 libpulse`。需要 Rust 1.92 及以上版本、C 链接器和[开发库](README.zh-CN.md)。即使关闭相应模块也需要音频和 D-Bus 开发库。使用 flake 时可进入 `nix develop`。

### Nix 找不到选项或文件

查看是否为用户或系统导入了[对应模块](../integration/nix.zh-CN.md)。Git flake 引用的文件需要纳入版本管理。选项报错时给相关输出的 `nix eval` 加上 `--show-trace`，构建失败用 `nix log`。沙箱通常无法读取主目录里的图片。

### CPU 或内存占用一直很高

关闭暂时不用的面板，看看是否频繁改写配置、重复重连或有脚本密集查询。持续读取可以用 `ses subscribe`。图片、缩放和屏幕数量都会影响内存。可以试试[精简布局](../../examples/configs/low-memory.toml)。如果占用持续增加，见[采样和诊断](../performance/README.zh-CN.md)。

[反馈问题](../security.zh-CN.md)前，删去私人路径、账号名、设备和网络标识、凭据、窗口标题、通知以及剪贴板内容。
