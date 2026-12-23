# 从 Waybar、DMS 或独立桌面工具迁移

[English](migration.md) · [手册](../README.zh-CN.md) · [安装](README.zh-CN.md) · [首次试用](tutorial.zh-CN.md) · [故障排查](troubleshooting.zh-CN.md)

你可以保留原桌面，只用 SES 的一个面板。先确认怎样重新启动原来的程序，再移交相应功能。试用期间尤其要**保留可用的终端快捷键、锁屏器、认证代理和备用登录入口**。

## 更改启动项前

1. 备份准备修改的合成器配置、启动命令、快捷键、用户单元或声明式配置。记录每个组件由谁启动、是否会自动重启。不要在公开报告中贴出[私人设置](../security.zh-CN.md)。
2. 查清当前的通知服务、托盘监听器和显示端、各输出的壁纸程序、剪贴板监听器、OSD 和硬件按键实际调用的程序。同一账号下嵌套的 Wayland 显示仍可能共用会话总线、systemd 用户管理器和启动器历史。需要独立接管服务时，请用单独的测试账号登录。
3. 在目标显示中运行 `ses stats`。若成功返回，表示该显示已有实例在运行。请保留原实例，另选显示进行试用。终端准备和首次运行前预期的 IPC 错误见[首次试用](tutorial.zh-CN.md)。

系统中如有 `busctl`，可以用下列命令查看会话总线中注册的名称及其持有者。没有运行进程的条目可能表示可按需激活的服务。还要检查原来的启动配置。即使没有匹配行，之后仍可能激活服务。

```sh
busctl --user list | grep -E 'org.freedesktop.Notifications|StatusNotifierWatcher|StatusNotifierHost'
```

## 先试面板或顶栏

在[源码目录](README.zh-CN.md)中选择下方一条守护进程命令，在前台运行。使用同一显示中的第二个终端进行检查。打开面板后按 Esc 返回终端。切换示例前，用 `ses quit` 结束**自己启动的试用实例**。

| 目标 | 启动命令 | 检查方法 |
| --- | --- | --- |
| 保留原 Shell | `ses daemon --read-only --config examples/standalone.toml` | 没有新顶栏。试用 `ses toggle audio` 和 `ses toggle hub`。 |
| 保留原播放器，单独打开 SES 媒体面板 | `ses daemon --read-only --config examples/media.toml` | `ses open media` 显示可用的 MPRIS 信息，也可能为空。 |
| 在测试登录会话中试用顶栏 | `ses daemon --read-only --config examples/configs/coexist.toml` | 顶栏显示时钟，支持时还会出现工作区和设备入口。两条顶栏可能同时占用屏幕空间。 |

[共存示例](../../examples/configs/coexist.toml)关闭了启动器、通知、托盘、剪贴板、壁纸、OSD、电源菜单和锁屏。这里的只读模式来自命令行参数。若重启时移除该参数，且 `services.readOnly` 未设为 true，便会启用原生设备控制。只读模式本身不会阻止配置中的顶栏、壁纸或 OSD 显示。

## 重建 Waybar 布局

用 [TOML](../configuration/README.zh-CN.md) 描述布局。SES 无法导入 Waybar 的 JSONC 或 CSS，也没有通用脚本组件。专用脚本和菜单可以继续独立使用。

| 原有功能 | SES 对应项 | 切换前检查 |
| --- | --- | --- |
| 工作区和焦点窗口 | 在 `bar.left` 加入 `workspaces` 和 `window-title` | 分别核对[合成器适配器](../integration/compositors.zh-CN.md)对两项功能的支持。任一项都可能缺失。 |
| 时钟与日历 | `bar.center = ["clock"]` 和 `ses toggle hub` | 点击时钟可查看已启用的日历、媒体和通知区域。 |
| 音频、背光、Wi-Fi 和电池 | 在 `bar.right` 加入 `audio`、`brightness`、`network` 和 `battery` | 用 `ses get audio` 或其他[观测主题](../integration/cli.zh-CN.md)对照读数。保留外接显示器亮度工具。 |
| 托盘 | 设置 `modules.tray = true`，并在 `bar.right` 加入 `"tray"` | 需要原生可写模式。下文说明了监听器和显示端的区别。 |
| 点击动作与自定义菜单 | 在合成器中绑定 `ses toggle control-center` 或单独的面板 | 其他自定义命令继续由合成器或独立工具执行。 |

从顶栏移除入口后，它可能移入控制中心。若连面板也不需要，请关闭对应模块。修改原顶栏的启动项前，用 `ses stats` 逐一检查输出。按输出覆盖的配置可能改变某一块屏幕的布局。

## 逐项迁移 DMS 或其他桌面功能

保留合成器的窗口规则、显示器配置、输入设置和全局快捷键。查清空闲管理、登录、锁屏、凭据、授权提示和输入法分别由谁提供。若其中任何一项依赖准备替换的 Shell，请先安排并测试独立的替代工具。仅向 logind 发送锁定请求无法保证屏幕已受保护。详见[会话管理](../modules/session.zh-CN.md)。

**启动器。** 若想搜索真实桌面条目但暂不启动应用，可把以下独立配置保存到新位置，命名为 `launcher-trial.toml`。它关闭启动历史，并保持各项后台功能关闭。

```toml
[bar]
enable = false

[modules]
launcher = true

[launcher]
history = false

[services]
readOnly = true
```

在上一个实例退出后，进入该文件所在目录启动试用。

```sh
ses check-config --config launcher-trial.toml &&
  ses daemon --read-only --config launcher-trial.toml
```

在另一个终端运行 `ses toggle launcher`。尝试按名称搜索并测试输入法组词。按 Tab 查看 Desktop Actions，按 Esc 逐层退出。用 `ses quit` 结束试用。准备实际启动应用时，请先检查可信桌面条目和[终端设置](../modules/launcher.zh-CN.md)，在副本中将 `services.readOnly` 设为 false，去掉 `--read-only` 后重启。先用空闲按键测试，再迁移原来的快捷键。

**硬件按键。** 每次按键只执行一条调节命令。可以保留原有音量和亮度命令，用 `modules.osd` 显示监测到的变化，也可改用 `ses key volume-up` 和 `ses key brightness-up` 等绑定。只保留一套 OSD。如果希望由 SES 选择 MPRIS 播放器，可使用 `ses key play-pause`。完整示例见[合成器绑定](../integration/compositors.zh-CN.md)。

**连接和会话操作。** 保留可用的网络连接和外部代理。[daily.toml](../../examples/daily.toml) 允许外部代理，依赖外部 Wi-Fi 代理，并在明确发起蓝牙操作时启用 SES 临时授权。VPN 编辑、夜间色温、阻止空闲、显示器布局和键盘设置继续交给独立工具。实际依赖锁屏前，请在可恢复的会话中测试可信锁屏器和解锁流程。

## 逐项移交后台功能

从可用配置复制一份到私人目录。每次修改前保存上一版。若候选文件名为 `trial.toml`，运行 `ses check-config --config trial.toml`。校验通过后，替换启动时选定的文件并执行 `ses reload`。切换路径或取消命令行只读限制时需重启。下方通知、托盘和剪贴板检查需要原生可写模式。

| 功能 | 如何避免冲突 | 如何检查交接 |
| --- | --- | --- |
| [通知](../modules/notifications.zh-CN.md) | 由原服务负责时，保持 `modules.notifications = false`。启用后，SES 会等待会话总线名称 `org.freedesktop.Notifications` 空闲。原持有者退出时，SES 可能随即接管。请检查其他服务是否会自动激活。 | 交接后 `ses get notifications` 应达到 `ready`。用 `ses open notifications` 查看新历史。旧记录不会导入。 |
| [托盘](../modules/tray.zh-CN.md) | 监听器跟踪条目，显示端绘制图标。SES 可以共用现有监听器。若支持的两个监听器名称都未被占用，SES 也可自行提供监听器。两个显示端可能重复显示图标。 | 查看 `ses get tray` 和 `ses stats` 中的 `outputs[].trayVisible`。监听器就绪时条目数也可能为零。旧式 XEmbed 图标需要单独的桥接程序。 |
| [壁纸与 OSD](../modules/display.zh-CN.md) | 原程序仍在测试布局中运行时，保持 `modules.wallpaper` 和 `modules.osd` 关闭。多个图层可能互相覆盖。每个输出只选一个壁纸程序。 | 检查 `ses stats` 中的 `outputs[].wallpaper` 和 `outputs[].osd`。OSD 只在提示显示期间有矩形尺寸。 |
| [剪贴板历史](../modules/clipboard.zh-CN.md) | 已有其他监听器记录复制内容时，保持 `modules.clipboard = false`。多个管理器可以同时记录同一份内容。SES 隐私模式无法暂停或清空其他工具。单独检查已有的磁盘历史。 | 启用后查看 `ses stats` 中的 `clipboard.listening`。SES 会跳过启动时已有的选区。只在测试会话里新复制无敏感信息的内容进行验证。用 `ses open clipboard` 打开面板，按 F2 可清空并暂停 SES 记录，或恢复记录。 |

确认所选功能均正常后，再[选择一种启动方式](README.zh-CN.md#配置与自启动)。检查正常登录、所有输出、快捷键和外部授权提示时，请保留备用登录入口。[完整桌面试用](tutorial.zh-CN.md#7-可选的完整桌面试用)会组合启用上述功能。

## 回退

1. 只对自己的前台试用实例执行 `ses quit`。若由用户单元托管，先确认它确实是测试实例，再用 `systemctl --user stop ses.service` 停止。通过原管理工具撤销启动项变更，避免进程意外重启。[Nix 部署](../integration/nix.zh-CN.md)可以恢复上一代。
2. 恢复备份的启动项、快捷键和配置文件。重新启动原 Shell，或只恢复已移交的顶栏、通知服务、托盘显示端、壁纸、OSD 和历史管理器。若原 Shell 已负责启动这些服务，请避免重复启动。
3. 检查原终端快捷键、锁屏器、授权代理和显示器布局。再次核对通知与托盘的持有者，然后在测试登录会话中发送一条不含敏感内容的通知进行验证。若仍有两条顶栏或重复提示，请同时检查合成器启动项与用户单元。
4. 保留试用文件，直到恢复后的环境正常工作。退出 SES 会释放它承担的角色，但无法撤销已经生效的设备变更、恢复已清空的历史或重建其他应用的设置。要回退可执行文件，请参见[更新与回退](README.zh-CN.md#更新与回退)。
