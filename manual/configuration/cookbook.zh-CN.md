# 配置示例

[English](cookbook.md) · [手册首页](../README.zh-CN.md)

每个例子都能单独放进 `~/.config/ses/config.toml`。组合使用时，把同一个表的内容合在一起。旧文件请看[升级方法](README.zh-CN.md#升级旧配置)。

## 只显示时间

```toml
[layout]
center = ["clock"]
```

## 调整高度和顺序

```toml
[layout]
height = 32
left = ["clock", "audio"]
center = ["workspaces", "window-title"]
right = ["network", "battery"]
iconOnly = ["audio"]
```

## 隐藏按钮或停用服务

隐藏蓝牙按钮后仍能运行 `ses open bluetooth`。要完全关闭蓝牙集成，把 `true` 改成 `false`。

```toml
modules.bluetooth.enable = true
layout.hidden = ["bluetooth"]
```

## 保留 Waybar，只用启动器

```toml
[modules.launcher]
enable = true

[layout]
hidden = ["launcher"]
```

在合成器里绑定 `ses toggle launcher`。

## 只在一块屏幕上显示顶栏

```toml
version = 2
[outputs.DP-1.layout]
height = 30
center = ["clock"]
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

使用本例前先退出原来的通知服务。[完整日用配置](../../examples/declarative/daily.toml)还会在内存里记录剪贴板历史。

```toml
modules.notifications.enable = true
modules.tray.enable = true
layout.right = ["tray", "network", "audio", "notifications"]
```

## 减少内存占用

```toml
[layout]
left = ["workspaces"]
center = ["clock"]
right = ["battery"]
```
