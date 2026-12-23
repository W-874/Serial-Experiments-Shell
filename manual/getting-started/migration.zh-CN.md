# 逐项迁移桌面功能

[English](migration.md) · [安装](README.zh-CN.md) · [故障排查](troubleshooting.zh-CN.md)

保留现有配置的副本、原登录入口，以及无需 Shell 界面即可使用的终端快捷键。记录启动每个组件的合成器命令或用户单元。在独立测试登录中每次只替换一项功能。需要单独的会话总线或 systemd 用户管理器时，请使用独立用户。同一账号下的另一个 Wayland 显示仍可能共用两者。

## 先试独立面板

保留当前顶栏、启动器、锁屏器与服务。在一个终端运行 `ses daemon --read-only --config examples/standalone.toml`，在另一个终端运行 `ses toggle audio` 或 `ses toggle hub`。该示例关闭顶栏、启动器和通知。只需媒体面板时可运行 `ses daemon --read-only --config examples/media.toml`，再运行 `ses open media`。切换示例前先用 `ses quit` 结束试用实例。

若想保留原来的配套工具并试用顶栏，将下方内容保存为 `trial.toml`，运行 `ses check-config --config trial.toml`。在未启动原顶栏的测试登录中试用 `ses daemon --config trial.toml`。两条顶栏同时运行可能重复占用屏幕空间。

```toml
[bar]
left = ["workspaces", "window-title"]
center = ["clock"]
right = ["audio", "battery", "control-center"]

[modules]
notifications = false
launcher = false
tray = false
clipboard = false
wallpaper = false
osd = false
power = false
lock = false

[services]
readOnly = true
```

## 从 Waybar 迁移

用 TOML 重新描述布局。SES 不导入 JSONC、CSS 或自定义脚本模块。仍需使用的脚本、监听器和专用组件可保留在独立工具中。

| 原有功能 | SES 对应项 | 切换前检查 |
| --- | --- | --- |
| 工作区和焦点窗口 | 在 `bar.left` 加入 `workspaces`、`window-title` | [适配器](../integration/compositors.zh-CN.md)需要收到相应数据。部分合成器只提供其中一项。 |
| 时钟与日历 | `bar.center = ["clock"]` 和 `ses toggle hub` | 点击时钟显示可用的日历、媒体和通知区域。 |
| 音频、背光、Wi-Fi 和电池 | 在 `bar.right` 加入 `audio`、`brightness`、`network`、`battery` | 例如用 `ses get audio` 核对读数。保留外接显示器亮度工具。 |
| 托盘 | `modules.tray = true` 且在 `bar.right` 加入 `"tray"` | 需要原生可写模式。可保留已有 watcher，同时运行两个显示端可能重复显示图标。 |
| 点击动作与自定义菜单 | 合成器绑定 `ses toggle control-center` 或具体面板 | 在合成器绑定或独立程序中保留任意命令。 |

删除顶栏入口后，它可能移入控制中心。若连面板也不需要，可关闭对应模块。按输出覆盖、分组和排除规则见[配置指南](../configuration/README.zh-CN.md)。

## 从 DMS 或分散的工具组合迁移

变更整套 Shell 前，先查清哪些程序负责锁屏、空闲管理、登录界面、凭据、授权提示、输入法和硬件按键。确保这些程序能独立运行。尤其要在可恢复的会话中测试可信锁屏器、身份认证和唤醒路径。仅向 logind 发送锁定请求无法保证屏幕已受保护。

1. 保留合成器的窗口规则、显示器排列和全局按键，启动上面的试用配置。启用真实控制前核对 `services.readOnly`。若用过 `--read-only`，还需去掉该参数并重启 SES。
2. 迁移独立启动器快捷键时，启用 `modules.launcher`，用空闲按键绑定 `ses toggle launcher`。测试名称查找、输入法、终端应用和 Desktop Actions。新绑定可用前先保留旧绑定。若保留原启动器，可继续关闭此模块。
3. 每个音量键或亮度键只执行一次调节。可保留原命令，仅启用 `modules.osd` 显示反馈，也可把原命令换成 `ses key volume-up`、`ses key brightness-up` 及相应的降低命令。关闭重复的 OSD。希望由 SES 选择 MPRIS 播放器时再绑定 `ses key play-pause`。详见[按键示例](../integration/compositors.zh-CN.md)。
4. 每个输出只使用一个壁纸程序。保留 mako 等通知服务时，设 `modules.notifications = false`。移交通知功能时，先让旧服务释放名称并检查是否会自动激活，再启用 SES。SES 无法导入旧历史。逐项启用后用 `ses get notifications` 和 `ses get tray` 检查。
5. 已用 cliphist 等工具保存历史时，保留 `modules.clipboard = false`。以后决定启用时，另行检查旧的监听命令和已保存历史。SES 在内存中记录后续复制内容。隐私开关不影响其他工具。
6. 完整配置可参考 [daily.toml](../../examples/daily.toml)。该示例依赖外部 Wi-Fi 代理，并启用临时 SES 蓝牙授权。仍委托外部处理的职责都应保留可信代理。VPN 编辑、夜间色温、阻止空闲、显示器排列和键盘设置继续使用外部工具。

确认所选模块可用后，为 SES 选择一种启动方式。避免合成器和用户单元重复启动。保留已验证的备用登录入口。

## 回退

用 `ses quit` 结束试用实例，或用 `systemctl --user stop ses.service` 停止托管的测试实例。通过原来的管理方式关闭自启动。恢复备份的自启动项与快捷键，再按需恢复原顶栏、通知服务、托盘显示端、OSD、壁纸和历史管理器。核对锁屏器和授权代理。[Nix 部署](../integration/nix.zh-CN.md)也可恢复上一代配置。确认恢复的会话正常后再移除试用文件。SES 退出会释放它承担的角色，无法撤销已生效的设备变更、重建已清空的历史或恢复其他应用的配置。
