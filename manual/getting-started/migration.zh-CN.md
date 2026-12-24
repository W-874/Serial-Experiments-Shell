# 与 Waybar、DMS 或 Noctalia 共用

[English](migration.md) · [手册首页](../README.zh-CN.md) · [快速开始](tutorial.zh-CN.md) · [自启动](autostart.zh-CN.md) · [隐私](../security.zh-CN.md)

可以先给 SES 的一个面板绑个快捷键，其他部分照旧使用。建议保留原来的启动配置，方便随时切换回来。

## 保留 Waybar，用 SES 调节音量

如果还在用 `panels.toml` 只读试用，先运行 `ses quit`。

在 `~/.config/ses/config.toml` 里关掉 SES 顶栏。如果已经有 `[layout]`，在里面添加或修改 `enable` 这一行。

```toml
version = 2
modules.audio.enable = true
layout.enable = false
```

如果某块屏幕单独设置了 `enable = true`，例如写在 `[outputs."DP-1".layout]` 下，那块屏幕仍会显示顶栏。想继续用单独的文件，就在自启动的 `ses daemon` 后加 `--config` 和文件的绝对路径。去掉 `--read-only` 才能调节音量。

使用这份配置时，系统托盘仍在 Waybar 上，通知也继续交给原来的服务。运行 `ses daemon` 后，另开终端执行 `ses toggle audio`。再执行一次就能关掉面板。

使用 niri 时，把启动命令写在 `~/.config/niri/config.kdl` 顶层，按键定义放进已有的 `binds` 块，选一个没有占用的组合键。保留 Waybar 的启动项。已经用[用户服务](autostart.zh-CN.md)启动 SES 时，省略 `spawn-at-startup`。

```kdl
spawn-at-startup "ses" "daemon"

binds {
    Mod+A repeat=false { spawn "ses" "toggle" "audio"; }
}
```

Sway 用户可以在 `~/.config/sway/config` 里这样写。

```sway
exec ses daemon
bindsym --no-repeat Mod4+a exec ses toggle audio
```

也可以在 Waybar 的音量模块里加上 `"on-click": "ses toggle audio"`，点击音量就能打开 SES 面板。两种方式都需要保持 SES 运行。如果只想看一看，参考[只读试用](tutorial.zh-CN.md#保留-waybar)。用命令行指定的只读模式，要重启 SES 才能解除。

## 换用 SES 顶栏

决定换顶栏时，移除 Waybar 的启动命令。如果是服务启动的，在原来的管理工具里停用它。两条顶栏同时运行，可能会各占一行屏幕空间。把之前的示例 换成下面这段就能显示新的布局。

```toml
version = 2
layout.left = ["workspaces", "window-title"]
layout.center = ["clock"]
layout.right = ["audio", "network", "battery", "control-center"]
```

SES 使用 TOML，没有导入 Waybar JSONC 和 CSS 的功能。可以按照原来的习惯选择[模块](../modules/README.zh-CN.md)和[配色](../integration/themes.zh-CN.md)。自定义脚本和菜单继续作为独立程序使用。

| Waybar 上的功能 | 在 SES 中的设置 |
| --- | --- |
| 工作区和当前窗口 | 左侧的 `workspaces` 和 `window-title`，取决于[合成器支持](../integration/compositors.zh-CN.md) |
| 时钟与日历 | 中间的 `clock`。用 `ses toggle hub` 也能看到可用的媒体和通知。 |
| 音量、背光、Wi-Fi、电池 | 右侧的 `audio`、`brightness`、`network`、`battery`。外接显示器继续用原来的亮度工具。 |
| 系统托盘 | 打开 `modules.tray`，在 `layout.right` 加入 `"tray"`。 |
| 菜单 | 给 `ses toggle control-center` 或单个面板绑定快捷键。 |

想把按钮放进控制中心，就把它写进 `layout.control-center`。想连同音量面板一起关闭，可设 `modules.audio.enable = false`。[共用配置示例](../../examples/configs/coexist.toml)把应用启动器和后台服务留给其他程序。

## 保留 DMS 或 Noctalia 的部分功能

只想用 SES 启动应用，可以用下面的配置，给 `ses toggle launcher` 绑定快捷键。这样不会添加顶栏，也不会记录启动历史。

```toml
version = 2
modules.launcher.history = false
layout.enable = false
```

只想用媒体控制的话，可以参考[独立播放器面板](../../examples/media.toml)，用 `ses toggle media` 打开。歌曲信息和播放操作仍由原来的播放器提供。

停用原来的桌面 Shell 之前，留意锁屏、空闲管理、密码存储、认证提示和输入法分别由谁提供。合成器的窗口规则和显示器设置可以继续用。保留一个能直接启动锁屏器的快捷键。SES 可以通过 logind [请求锁屏](../modules/session.zh-CN.md)，屏幕仍需要外部锁屏器保护。

## 按需迁移后台服务

以下功能在新配置里默认关闭。套用较完整的示例时要留意，[隐藏顶栏](../modules/bar.zh-CN.md)不会停掉这些服务。

- **通知**。停用旧通知服务及其自启动项后，再设置 `modules.notifications.enable = true`。如果总线名称被占用，SES 会等待。原服务退出后，SES 可能接手后续通知。[通知历史](../modules/notifications.zh-CN.md)从新收到的通知开始记录。
- **系统托盘**。Watcher 负责登记应用，Host 负责显示图标。SES 可以共用已有的 Watcher，也可以自己提供。两个 Host 同时显示时，图标会重复。旧式 [XEmbed 应用](../modules/tray.zh-CN.md)需要额外的桥接程序。
- **剪贴板**。运行 `ses open clipboard` 打开剪贴板。若仍在记录，在面板内按 F2，确认显示“隐私模式 · 已暂停记录”后再复制敏感内容。已暂停时再按 F2 会恢复记录。重新连接时会跳过当时剪贴板里的内容。F3 或垃圾桶按钮会先询问，再按 Enter 或点确认才会清空全部记录。Esc 取消。
- **壁纸和屏幕提示**。每块屏幕留一个壁纸程序即可。关闭重复的提示层，同一硬件按键只绑定一条命令，避免按一次音量键却调了两次。详见[多显示器与屏幕提示](../modules/display.zh-CN.md)。

嵌套运行合成器时，两个桌面仍可能共用会话总线、用户服务和应用启动历史。需要让通知或托盘服务完全独立时，可以用另一个账户登录。

## 切回原来的桌面

把 Waybar 的 `on-click`、合成器里的快捷键和改过的 `include` 恢复原样，再重载这两份配置。

根据启动方式运行 `ses quit` 或 `systemctl --user stop ses.service`，删除 SES 的自启动项，恢复原来的配置并重新启动之前停掉的程序。使用 Nix 时也可以[切回上一代配置](../integration/nix.zh-CN.md)。切换桌面 Shell 后，试一下锁屏快捷键是否仍然有效。
