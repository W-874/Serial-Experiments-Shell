# 配置示例

[English](cookbook.md) · [手册首页](../README.zh-CN.md)

下面每段 TOML 都可以单独放进 `~/.config/ses/config.toml`。组合使用时，把同一节里的字段写在一起，每个键只保留一份。`left`、`center` 和 `right` 会分别替换整个区域的列表。[Home Manager](../integration/nix.zh-CN.md) 用户可以把相同的字段写在 `programs.ses.settings` 下。

## 只显示时间

```toml
[bar]
left = []
center = ["clock"]
right = []
```

点时钟仍然能打开日历。还想关掉多余的面板，可以参考 [clock.toml](../../examples/configs/clock.toml)。想加上工作区和音量，可以从 [minimal.toml](../../examples/configs/minimal.toml) 开始。

## 调整高度和顺序

```toml
[bar]
height = 32
left = ["workspaces", "launcher"]
center = ["clock"]
right = ["network", "audio", "battery", "control-center"]
iconOnly = ["audio"]
```

启动器移到了工作区后面，音量只显示图标。顶栏高度范围是 20–64 个逻辑像素。还可以参考[笔记本](../../examples/configs/laptop.toml)、[台式机](../../examples/configs/desktop.toml)和[工作站](../../examples/configs/workstation.toml)的布局。

## 隐藏按钮或停用服务

从顶栏移除 `"bluetooth"` 后，仍然能用 `ses open bluetooth` 打开蓝牙，控制中心也可能收纳它。如果只想通过命令打开，可以同时从控制中心排除。

```toml
[bar]
right = ["network", "audio", "control-center"]

[controlCenter]
exclude = ["bluetooth"]
```

如果在 SES 里完全用不到蓝牙，就在 `[modules]` 下关闭。SES 会停止请求蓝牙数据，系统里的蓝牙开关和 BlueZ 服务保持原样。剪贴板、通知和托盘隐藏按钮后仍能在后台运行，想停用时也在这里关。

```toml
[modules]
bluetooth = false
clipboard = false
notifications = false
tray = false
```

## 保留 Waybar，只用启动器

```toml
[bar]
enable = false

[modules]
launcher = true
```

在[合成器](../integration/compositors.zh-CN.md)里绑定 `ses toggle launcher`，平时不显示 SES 顶栏，按快捷键才出现启动器。其他已启用的面板仍能通过命令打开。例如把 `ses toggle audio` 绑到音量快捷键。

## 只在一块屏幕上显示顶栏

把 `DP-1` 换成 `ses stats` 里的显示器名称。打开面板也可以指定屏幕，例如 `ses open audio --output DP-1`。[壁纸和屏幕提示](../modules/display.zh-CN.md)有各自的规则。

```toml
[bar]
enable = false

[outputs."DP-1"]
enable = true
height = 30
```

## 换字体和配色

```toml
[theme]
font = "JetBrains Mono"
cjkFont = "Noto Sans CJK SC"
iconFont = "JetBrainsMono Nerd Font"
preset = "tokyo-night"
```

先安装这些字体，也可以换成本机已有的字体族。深色可以试 `"catppuccin-mocha"`，浅色可以试 `"catppuccin-latte"`。还可以[对比十套预设](../integration/palettes.zh-CN.md)、[单改某种颜色](../../examples/configs/palette.toml)或[导出终端配色](../integration/themes.zh-CN.md)。输入中文还需要在合成器中启用输入法。另见[中文配置](../../examples/configs/zh-CN.toml)和[终端设置](../../examples/configs/terminal.toml)。

## 从其他桌面 Shell 切换

只想换顶栏时，调好布局再去掉原来的顶栏启动项。如果还想接管通知和托盘，先停用旧通知服务并移除旧托盘，再合并下面的配置。要在顶栏显示托盘，再把 `"tray"` 加进 `bar.right`。也可以通过控制中心或 `ses open tray` 访问托盘。

```toml
[modules]
notifications = true
tray = true

[bar]
right = ["tray", "network", "audio", "control-center"]
```

[daily.toml](../../examples/daily.toml) 还开启了壁纸、屏幕提示和内存中的剪贴板历史。[迁移指南](../getting-started/migration.zh-CN.md)介绍如何先试用面板和切回原来的配置。升级前保留可用的文件。改错时可以用 `ses check-config` 查看原因，再恢复备份。运行中的 SES 会继续使用上一次有效的设置。

## 减少内存占用

可以从这份[精简布局](../../examples/configs/low-memory.toml)开始。它省去了窗口标题跟踪、应用索引、封面、额外背景和历史记录。想用脚本读取音量，又不想一直打开面板，见 [IPC](../integration/ipc.zh-CN.md)。本页 Shell 命令适用于 sh、Bash、zsh 和 fish。

```toml
[bar]
left = ["workspaces"]
right = ["audio", "battery"]
iconOnly = ["audio"]

[modules]
window-title = false
launcher = false
media = false
clipboard = false
notifications = false
tray = false
wallpaper = false
osd = false
control-center = false
```
