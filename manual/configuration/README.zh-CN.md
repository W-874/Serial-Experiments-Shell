# 配置手册

[English](README.md) · [手册首页](../README.zh-CN.md) · [全部字段与默认值](fields.zh-CN.md) · [配置示例](cookbook.zh-CN.md) · [模块索引](../modules/README.zh-CN.md)

打开或新建 `~/.config/ses/config.toml`，只写想改的设置就行。例如下面这份[精简配置](../../examples/configs/minimal.toml)在顶栏上保留工作区、时间和音量，笔记本上还会显示电量。

```toml
[bar]
left = ["workspaces"]
center = ["clock"]
right = ["audio", "battery"]

[modules]
launcher = false
control-center = false
```

![没有电池的台式机上，精简顶栏只显示工作区、时钟和音量](../../assets/screenshots/live-minimal.png)

保存后就能看到变化。如果文件里已经有 `[bar]` 或 `[modules]`，直接改里面的键。TOML 里同一个表和键只能定义一次。本页命令适用于 sh、Bash、zsh 和 fish。

[配置文件位置](#配置文件位置) · [热重载](#热重载) · [顶栏](#顶栏布局) · [模块与面板](#模块与面板) · [外观](#外观) · [Home Manager](#nix-设置) · [完整配置文件](#完整配置文件)

## 配置文件位置

运行 `ses check-config`，`OK` 后面就是选中的路径。SES 只读**一份文件**。有用户配置时，系统配置中额外写的设置不会合并进来。省略的字段都沿用程序自带的默认值。

1. 启动时指定了 `--config FILE`，就只读这份文件。相对路径从命令的工作目录算起。指定的文件不存在时会报错。
2. 没有指定文件时，先找 `$XDG_CONFIG_HOME/ses/config.toml`。变量未设置、为空或为相对路径时，改用 `$HOME/.config/ses/config.toml`，其中 `HOME` 必须为绝对路径。
3. 其次按顺序在 `XDG_CONFIG_DIRS` 的各个绝对目录中查找 `ses/config.toml`。目录用冒号分隔，未设置或为空时使用 `/etc/xdg`。遇到失效的符号链接、无法读取或解析的文件时，会报错并停止查找。
4. 找不到文件时，SES 使用内置默认值，开始监听用户配置路径。即使目录还没创建，`check-config` 也可能显示这条路径。既没有可用的用户路径，也没有系统配置时，用 `--config` 指定文件。

配置文件使用 UTF-8 编码，大小不超过 1 MiB，可以用符号链接指向普通文件。图片的相对路径从选中的 TOML 所在目录算起，即使 TOML 是符号链接也一样。例如在默认配置里写 `image = "art/bg.png"`，对应 `~/.config/ses/art/bg.png`。字体文件必须写绝对路径。TOML 里的 `~` 和 `$HOME` 不会展开。目录、显示连接和字体查找还会受到[环境变量](../integration/environment.zh-CN.md)影响。

## 热重载

[字段参考](fields.zh-CN.md)里的所有设置都支持热重载。保存、替换文件或切换符号链接后，修改通常会立即生效。只改配色或字体时，当前面板会保持打开。其他改动可能关闭面板。

| 遇到的情况 | 怎么处理 |
| --- | --- |
| 写错配置，重载失败 | 根据 `ses check-config` 提示的行号修正后再保存。SES 会沿用上一份有效配置。 |
| 文件监听不可用，或只换了图片 | 运行 `ses reload`。选中的 TOML 文件必须存在。壁纸可能稍后才解码完成。 |
| 替换了同一路径下的字体文件 | 重启 SES 或改用另一路径，刷新缓存的字体。 |
| 更换路径、环境变量或启动参数 | 重启 SES。原先读取系统配置的实例不会在重载时切换到新建的用户配置。 |

如果用另一份文件启动，检查时也要指定同一个文件，例如 `ses check-config --config ~/.config/ses/panels.toml`。这条命令可以在 SES 启动前运行。即便模块已关闭，字段名、类型、范围和布局也要有效。需要图片时还会尝试解码。字体能否加载、终端是否安装、系统服务是否授权，要到实际运行时才能判断。其他情况见[故障排查](../getting-started/troubleshooting.zh-CN.md)。

## 顶栏布局

`[bar]` 设置屏幕上沿的顶栏。`height` 默认为 26 个逻辑像素，可设为 20–64。顶栏位置、间距、字号和 24 小时制时间格式是固定的。当前没有动画设置。

- `left` 可按任意顺序放置 `launcher`、`workspaces` 和 `window-title`。
- `center` 可写 `["clock"]` 或 `[]`。
- `right` 可放 `control-center` 以及[控制中心能收纳的按钮](../modules/panels.zh-CN.md#控制中心)。
- `iconOnly` 可以隐藏 `network`、`audio`、`brightness` 和 `battery` 的百分比，按钮仍然可以操作。

列表会替换整个区域。三个区域合起来，每个模块只能出现一次。`iconOnly` 是单独的列表，内部也不能重复。[顶栏](../modules/bar.zh-CN.md)变窄时，时钟始终居中。带百分比的按钮根据数字位数占用 50、58 或 66 个逻辑像素，只显示图标时占 35 个。

### 多显示器

每个 `[outputs."名称"]` 都继承全局顶栏布局。显示器名称可以从 `ses stats` 查到。下面的配置让 `DP-1` 恢复显示百分比，在 `HDMI-A-1` 上隐藏顶栏。即使某台显示器暂时没接上，合并后的布局也要有效。

```toml
[bar]
iconOnly = ["audio", "network"]

[outputs."DP-1"]
height = 30
iconOnly = []

[outputs."HDMI-A-1"]
enable = false
```

屏幕缩放和排列在[合成器](../integration/compositors.zh-CN.md)里设置。`[compositor]` 下的 `adapter` 决定 SES 从哪里读取工作区、标题和焦点信息。一般保留 `"auto"` 就行，需要指定来源时再改为 `"wayland"` 或 `"niri"`。

## 模块与面板

想去掉一个按钮，改顶栏布局。想关闭整项功能，改 `[modules]`。想保留面板、隐藏顶栏，在 `[bar]` 下写 `enable = false`。

例如，这份配置从顶栏和控制中心的自动收纳列表里去掉音量，但仍然可以用 `ses open audio` 打开音量面板。

```toml
[bar]
right = ["network", "control-center"]

[controlCenter]
exclude = ["audio"]
```

`[controlCenter]` 下的 `pinned` 固定按钮，`order` 让指定项目排在前面，`autoCollect` 自动收纳当前屏幕顶栏没有显示的控件。同一项不能同时写在 `pinned` 和 `exclude` 中。

| 想改什么 | 对应设置 |
| --- | --- |
| [日历和播放控件](../modules/panels.zh-CN.md) | `clock` 控制信息中心。`calendar` 和 `media` 也各有独立面板。 |
| [音量和输入](../modules/audio.zh-CN.md) | `audio` 和 `microphone` 分别开关。`services.volumeLimit` 也限制应用音量。 |
| [电池和背光](../modules/power.zh-CN.md) | `battery`、`brightness` 和 `power-profiles` 可以分别开启。 |
| [网络和蓝牙](../modules/radios.zh-CN.md) | `network` 和 `bluetooth` 需要认证时，在 `[services]` 下用 `externalAgents` 沿用已有代理，或开启 `networkAgent` 和 `bluetoothAgent`。 |
| [会话控制](../modules/session.zh-CN.md) | `power` 打开会话菜单，`lock` 请求锁屏。`display` 和 `keyboard` 提示到合成器里修改设置。 |
| [应用启动器](../modules/launcher.zh-CN.md) | `[launcher]` 下用 `terminal` 指定终端及参数，用 `history` 选择是否保留使用记录。 |

设置 `services.readOnly = true` 后，可以查看设备和搜索应用，不能改设备、启动程序、切换工作区或执行会话操作。通知服务、系统托盘和剪贴板历史也会停用。用 `--read-only` 启动时，热重载后仍保持只读。

### 后台服务

隐藏按钮不会停止已启用的服务。想把某项功能交给其他程序，在 `[modules]` 下把对应的开关设为 `false`。以下五项默认都关闭。

- [通知](../modules/notifications.zh-CN.md)的 `notifications` 表里，`historyLimit` 限制历史条数，`maxVisible` 限制同时弹出的条数，`timeoutMs` 控制时长。`quiet` 和 `popups` 只影响弹窗。
- [系统托盘](../modules/tray.zh-CN.md)用 `tray.maxItems` 限制折叠前能看到的图标数量。
- [剪贴板](../modules/clipboard.zh-CN.md)历史功能开启后会立即开始记录。想在启动时暂停记录，设置 `clipboard.privacy = true`。`historyLimit` 和 `maxBytes` 限制容量，`filterSensitive` 和 `shortNumberFilter` 过滤文字。
- [壁纸](../modules/display.zh-CN.md#壁纸)只需在 `[modules]` 下写 `wallpaper = true`。想用图片，在 `[wallpaper]` 下加 `image` 和 `mode = "fill"`。纯色背景只要改 `color`。
- [屏幕提示](../modules/display.zh-CN.md#屏幕提示)的 `osd` 表里用 `output`、`position`、`margin` 和 `timeoutMs` 设置音量、静音和亮度提示。

## 外观

在 `[theme]` 下用 `preset` 选择预设。`font`、`cjkFont` 和 `iconFont` 分别设置正文、中日韩文字和图标字体。`mediaCover` 可指定一张 PNG 作为播放器的备用封面。`radius` 目前只接受 `0`。

```toml
[theme]
preset = "catppuccin-mocha"

[bar]
height = 32
```

![顶栏高度为 32 像素，使用 Catppuccin Mocha 配色](../../assets/screenshots/live-full.png)

在 `[theme.palette]` 下可以单独改某种颜色。`background` 和 `surface` 分别是顶栏与面板底色。`foreground` 和 `secondary` 控制文字颜色。`accent` 与 `onAccent` 用于选中项和上面的文字。其余状态用 `track`、`border`、`hover`、`disabled`、`danger`、`success` 和 `warning`。详见[对比度与配色导出](../integration/themes.zh-CN.md)和[预设配色对比](../integration/palettes.zh-CN.md)。

## Nix 设置

启用 [NixOS 或 Home Manager 模块](../integration/nix.zh-CN.md)后，本页开头的例子可以这样写。由 Nix 生成配置时，直接修改 Nix 源文件。

```nix
programs.ses.settings = {
  bar.left = [ "workspaces" ];
  bar.center = [ "clock" ];
  bar.right = [ "audio" "battery" ];
  modules.launcher = false;
  modules.control-center = false;
};
```

## 完整配置文件

打开下面的文件，可以直接把内容复制到自己的配置里。想单独试用，可以另存为文件，退出正在运行的 SES 后用 `ses daemon --config FILE` 启动。只想改一两处时，可以看[配置示例](cookbook.zh-CN.md)。

| 文件 | 适用情况 |
| --- | --- |
| [minimal.toml](../../examples/configs/minimal.toml) | 工作区、时钟、音量和电量 |
| [clock.toml](../../examples/configs/clock.toml) | 只显示时间，点击打开日历 |
| [laptop.toml](../../examples/configs/laptop.toml) | 笔记本的亮度、电源模式和屏幕提示，音量上限为 85% |
| [workstation.toml](../../examples/configs/workstation.toml) | 台式机顶栏放麦克风，关闭电池和背光 |
| [desktop.toml](../../examples/configs/desktop.toml) | 托盘、通知和壁纸，剪贴板历史启动时暂停 |
| [panels.toml](../../examples/configs/panels.toml) | 无顶栏的只读面板，不启用应用启动器 |
| [coexist.toml](../../examples/configs/coexist.toml) | 沿用其他程序的应用启动器、会话操作和后台服务 |
| [displays.toml](../../examples/configs/displays.toml) | 各屏幕使用不同布局和提示位置 |
| [hidpi.toml](../../examples/configs/hidpi.toml) | 高分辨率屏幕下调整顶栏高度和文字密度 |
| [zh-CN.toml](../../examples/configs/zh-CN.toml) | 设置中文字体，配合已有的 Wayland 输入法搜索 |
| [palette.toml](../../examples/configs/palette.toml) | 修改部分颜色 |
| [terminal.toml](../../examples/configs/terminal.toml) | 用 Foot 打开终端应用，沿用已有的认证代理 |
| [low-memory.toml](../../examples/configs/low-memory.toml) | 去掉标题、专辑封面、历史记录服务和屏幕提示 |

[展开的默认值](../../examples/configs/defaults.toml)适合对照查阅。用它改配色时，先去掉显式写出的调色板。
