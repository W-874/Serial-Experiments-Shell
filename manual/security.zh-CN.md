# 隐私与权限

[English](security.md) · [手册首页](README.zh-CN.md)

用登录桌面的普通用户运行 SES。剪贴板历史、通知服务、托盘、壁纸和屏幕提示默认关闭。[日用示例](../examples/daily.toml)会启用这五项。只隐藏按钮不会停止后台服务。

## 只查看设备状态

`ses daemon --read-only` 可以查看实时读数。在进程退出前，它禁止操作设备、切换工作区、启动应用、记录剪贴板、接管通知和托盘。屏幕上仍可能出现私人信息。下面的[配置](configuration/README.zh-CN.md)隐藏顶栏，保留 `ses open audio` 等面板。

```toml
version = 2
layout.enable = false
modules.window-title.enable = false
modules.launcher.enable = false
modules.clipboard.enable = false
modules.notifications.enable = false
modules.tray.enable = false
modules.wallpaper.enable = false
modules.osd.enable = false
modules.lock.enable = false
modules.power.enable = false
services.readOnly = true
modules.audio.enable = true
```

## 屏幕上可能出现的信息

| 来源 | 可能包含个人信息的数据 |
|---|---|
| Wayland 和可选的 niri IPC | 显示器名称和尺寸、工作区名称与 ID、窗口标题和应用 ID、焦点、发送给 SES 图层的输入，以及启用后读取的剪贴板内容。 |
| 本地文件 | 配置中的路径、字体、图标、壁纸、媒体封面、XDG 应用条目和启动器排序记录。本地路径也可能指向挂载的文件系统。 |
| 音频与电源 | 音频设备和播放应用、音量、静音状态、电池状态、电源模式、背光数值。音频控制读取服务端元数据和音量设置。SES 没有麦克风录音功能。 |
| NetworkManager 和 BlueZ | Wi-Fi 名称、信号和已保存的连接信息、IP 地址、DNS 和网关、设备名称、配对及连接状态。 |
| 会话服务 | MPRIS 曲名和艺人名、本地封面、托盘图标和菜单、通知正文与操作。系统登录服务还可提供当前会话状态和可用操作。 |

顶栏、面板、后台服务和订阅都可能请求数据。共享屏幕时，别人也能看到显示的内容。合成器和输入法可能接触到输入的文字。SES 在启动器搜索时会向输入法提供[光标周围的文字](../src/wayland/ime.rs)，在剪贴板搜索时会略去这部分。

## 复制密码之前

运行 `ses open clipboard` 打开剪贴板。若仍在记录，在面板内按 F2，确认显示“隐私模式 · 已暂停记录”后再复制敏感内容。已暂停时再按 F2 会恢复记录。重新连接时会跳过当时剪贴板里的内容。F3 或垃圾桶按钮会先询问，再按 Enter 或点确认才会清空全部记录。Esc 取消。

有 data-control 权限时，SES 监听第一个输入席位的常规剪贴板，跳过连接时的内容和主选择区。之后复制的 UTF-8 文字、PNG 和 JPEG 可以保存在内存中。默认上限为 50 条记录、16 MiB，先淘汰最旧的记录，没有按时间过期的限制。[敏感内容标记](../src/clipboard/history.rs)可以阻止读取。`filterSensitive` 收到文字后才检查，可能漏掉秘密，尤其是图片里的信息。

选中记录后，SES 会向其他应用[提供原始数据](../src/clipboard/wayland.rs)。历史只存在内存里，断线重连和普通重载都会保留。缩小容量时先删最旧的条目。更改敏感内容过滤策略、关闭模块或退出进程会清空历史。清空时 SES 也会释放自己持有的选择内容。部分[缓冲区](../src/clipboard/transfer.rs)释放时会擦除，其他程序、交换空间、画面缓冲区和崩溃转储仍可能留有副本。

## 通知和托盘菜单

勿扰模式和 `popups = false` 只隐藏弹窗，[通知](modules/notifications.zh-CN.md)仍会进入列表。想停止接收就关闭 `modules.notifications`。SES 会等待 `org.freedesktop.Notifications` 名称空出。只有实际发给 SES 的通知会进入[内存列表](../src/backend/native/notifications/store.rs)，默认保留最多 50 条已过期的消息。失去总线名称或退出会清空列表。

弹窗消失后，通知可能仍然有效。临时通知过期后会移除，其他通知可以留在历史中，操作按钮失效，直到手动移除或清空。发送方可以指定应用 ID。点击通知可能启动与该 ID 匹配的本机应用。SES 不会把通知里的文字、网址或路径当作启动命令。文字和图标由应用提供，通知按钮和[托盘菜单](modules/tray.zh-CN.md)可能让对应程序执行操作。点击前留意来源。

## 文件与命令

注意配置文件、符号链接和引用文件的写入权限。自动重载可能开启记录或改变终端程序。不要把凭据写进 TOML、模板或命令行。其他用户也可能读取 Nix store 的文件。[主题导出](integration/themes.zh-CN.md)只做颜色替换，生成的内容由目标应用解释。

[应用启动器](modules/launcher.zh-CN.md)会检查文件属主和元数据，拒绝所有用户都能写入的条目，并分别解析 [Exec 参数](../src/launcher/exec.rs)。搜索词不会变成命令。桌面条目本身可以调用 Shell、通过 D-Bus 激活应用或运行外部程序。使用可信的条目、`PATH`、`modules.launcher.terminal` 和 [`SES_SYSTEMD_RUN`](../src/launcher/service.rs)。字体匹配会调用 `fc-match`。

成功启动应用后，SES 可以更新 [`$XDG_STATE_HOME/ses/launcher.json`](../src/launcher/history.rs)，通常是 `~/.local/state/ses/launcher.json`。最多保存 512 个桌面条目的 ID、次数和相对顺序，不含搜索词、参数或时间戳。新文件只有本人可访问，无法安全更新或被占用时会跳过。`modules.launcher.history = false` 停止读写。用 `ses launcher clear-history` 可以清除保存的启动记录。

## 同一用户的其他进程

[IPC 套接字](integration/ipc.zh-CN.md)所在的运行目录保持 `0700` 权限。控制套接字依赖文件系统权限，事件流还会检查用户 ID。以本人身份访问的进程可以显示面板、重载、退出、读取服务状态和操作硬件按键，包括麦克风静音。不要转发套接字。客户端不能直接获取剪贴板内容、通知正文、网络名称或凭据，也不能批准提示、指定任意命令或请求关机。

## 网络访问和认证

SES 不发送遥测、崩溃报告或更新请求。[封面](../src/backend/native/art.rs)来自本地文件。[D-Bus](../src/backend/native/bus.rs)、niri 和本地控制使用 Unix 套接字。[PulseAudio](https://wiki.freedesktop.org/Software/PulseAudio/FAQ/) 可以通过 `PULSE_SERVER` 选择远程[音频服务器](../src/backend/native/audio.rs)。挂载的文件系统、应用、NetworkManager 和 BlueZ 可能与其他设备通信。

三项[代理选项](modules/radios.zh-CN.md)默认关闭。`services.externalAgents` 允许已有代理协助，`modules.network.agent` 和 `modules.bluetooth.agent` 允许 SES 临时弹出提示。保留系统权限设置，使用可信的授权代理。

在未锁定的前台会话中主动操作后，[临时代理](../src/backend/native/agent.rs)会核对服务属主和操作对象。一次操作限时 90 秒，其中提示限时 60 秒。关闭面板会拒绝待处理的提示，锁屏或睡眠会撤销授权。已提交的操作仍可能完成。[密码](../src/backend/native/prompt.rs)在输入框中隐藏，短暂保留后通过 D-Bus 发送，不进入诊断信息和启动历史。核对全部数字，拒绝意外请求。

新建的个人 WPA-PSK 和 SAE 连接会请求使用[临时配置](https://www.networkmanager.dev/docs/api/latest/gdbus-org.freedesktop.NetworkManager.html)并[不保存密码](https://www.networkmanager.dev/docs/api/latest/nm-settings-nmcli.html)，断开时结束。[修改自动连接或忘记网络](../src/backend/native/network/edit.rs)会更改已保存的设置。退出 SES 后，BlueZ 仍可分别保留配对和信任状态。SES 拒绝无关请求，不接管[默认蓝牙代理](https://bluez.readthedocs.io/en/latest/agent-api/)。

## 锁屏和退出会话

保留可用的外部锁屏程序和直接调用它的快捷键。`ses open lock` 打开确认页，确认后 SES 请求 `Session.Lock`，最多等三秒接收 [`LockedHint`](https://www.freedesktop.org/software/systemd/man/latest/org.freedesktop.login1.html)。保护屏幕和验证身份由锁屏程序负责。未确认锁定时，离开电脑前直接使用锁屏程序。

确认[会话操作](modules/session.zh-CN.md)前先保存工作。[会话服务](../src/backend/native/session.rs)会再次检查前台状态、会话和 logind 属主。系统策略、阻止操作的应用和认证要求都可能影响结果。注销会请求结束会话，关闭面板无法撤回。`ses quit` 只退出 SES。

[反馈问题](../CONTRIBUTING.zh-CN.md)时检查截图、日志和命令输出，去掉个人信息、路径、标题、消息、地址和凭据。涉及安全问题时优先使用维护者提供的私下反馈渠道。
