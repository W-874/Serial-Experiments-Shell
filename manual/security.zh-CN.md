# 安全与隐私

[English](security.md) · [模块](modules/README.zh-CN.md) · [CLI 与 IPC](integration/cli.zh-CN.md) · [故障排查](getting-started/troubleshooting.zh-CN.md)

请以图形会话所属的普通用户身份运行 SES。守护进程使用该账号的文件访问权限、显示连接、应用搜索路径和服务权限。**无需连接桌面即可用 `ses render hub` 预览。** 先检查输出路径，渲染可能覆盖已有 PNG。

## 选择试用方式

| 模式 | 作用范围 |
|---|---|
| `ses daemon --mock` | 模拟设备和桌面数据。仍会读取配置和素材、打开 IPC 套接字并绘制真实 Wayland 图层。不会启动真实应用或捕获剪贴板。 |
| `ses daemon --read-only` | 可读取实时服务数据，显示窗口标题、应用条目、壁纸和 OSD。禁止写入设备、启动应用、切换工作区。不会接管通知、运行托盘或记录剪贴板。命令行限制在重载后仍生效。 |
| `ses daemon` | 默认使用原生服务，允许配置和系统策略许可的操作。内置默认值关闭剪贴板历史、通知服务、托盘、壁纸和 OSD。[daily.toml](../examples/daily.toml) 启用了以上全部功能。 |

守护进程启动时选定并监听一份[配置文件](configuration/README.zh-CN.md)。移除图标或隐藏顶栏后，已启用的后台功能和 IPC 面板仍然可用。要停止采集，请关闭对应模块。与现有 Shell 同时试用时，可从 [standalone.toml](../examples/standalone.toml) 开始，或使用下面的完整配置。

```toml
[bar]
enable = false

[modules]
window-title = false
launcher = false
clipboard = false
notifications = false
tray = false
wallpaper = false
osd = false
lock = false
power = false

[services]
readOnly = true
```

这个配置仍能用 `ses open audio` 等命令查看面板。若试用期间配置可能变动，建议同时传入 `--read-only`。`--read-only` 和 `--mock` 都不提供进程隔离。测试涉及隐私的功能时，请使用一次性显示连接、隔离的会话总线和系统总线，以及合成数据。

## SES 可以读取哪些数据

模块会根据可见控件、已打开的面板、后台功能和观察客户端的需求请求数据。例如，即使顶栏没有网络图标，`ses subscribe network` 也能使相关后端保持运行。

| 来源 | 可能包含个人信息的数据 |
|---|---|
| Wayland 和可选的 niri IPC | 输出名和尺寸、工作区名称与 ID、窗口标题和应用 ID、焦点、发送给 SES 图层的输入，以及启用后读取的剪贴板内容。 |
| 本地文件 | 配置中的路径、字体、图标、壁纸、媒体封面、可选的附近分享快照、XDG 应用条目和启动器排序记录。本地路径也可能指向挂载的文件系统。 |
| 音频与电源 | 音频设备和播放应用、音量、静音状态、电池状态、电源模式、背光数值。音频控制读取服务端元数据和音量设置。SES 没有麦克风录音功能。 |
| NetworkManager 和 BlueZ | Wi-Fi 名称、信号和已保存的连接信息、IP 地址、DNS 和网关、设备名称、配对及连接状态。 |
| 会话服务 | MPRIS 曲名和艺人名、本地封面、托盘图标和菜单、通知正文与操作。系统登录服务还可提供当前会话状态和可用操作。 |

旁观者和屏幕共享的观看者可能看到这些信息。处理搜索输入的合成器或输入法可以看到键入的内容。SES 会通过 text-input-v3 将启动器搜索词作为上下文提供给输入法。剪贴板搜索不会提供上下文。详见[输入法实现](../src/wayland/ime.rs)。

## 网络活动和遥测

本版本没有遥测、用户追踪、远程崩溃上传或联网更新检查，也没有用于下载封面或其他内容的内置 HTTP 客户端。[媒体封面](../src/backend/native/art.rs)从本地文件解码。附近分享读取本地快照进行演示，不发现附近设备，也不传输文件。

SES 的 [D-Bus 连接](../src/backend/native/bus.rs)、本地 IPC 和可选的 niri IPC 使用 Unix 套接字。**音频连接取决于 PulseAudio 客户端配置。** [SES 使用默认服务端](../src/backend/native/audio.rs)，[libpulse 可以根据配置连接远程服务](https://wiki.freedesktop.org/Software/PulseAudio/FAQ/)，例如通过 `PULSE_SERVER` 指定。如果要求仅使用本地连接，请检查这些设置。NetworkManager 和 BlueZ 可按用户要求扫描和建立连接。启动的应用、接入的服务和输入法有各自的联网策略。

## 剪贴板内容的生命周期和隐私模式

[剪贴板历史](modules/clipboard.zh-CN.md)需要显式启用。原生守护进程允许写入且能访问数据控制协议时，后台线程监听第一个公布的座席的常规剪贴板，关闭面板后仍会继续。每次连接都跳过初始选择，忽略主选择区，接收之后复制的 UTF-8 文本、PNG 和 JPEG。

- 原始数据、搜索文本和预览保存在内存中。默认最多保留 50 条，历史数据预算为 16 MiB。超限优先淘汰最早的记录，不按时间自动过期。选中一条记录后，SES 会通过剪贴板向其他应用提供原始内容。
- 读取正文前，SES 会跳过带有可识别敏感 MIME 标记的内容。默认的 `filterSensitive = true` 在**收到文本后**才检查内容。它可能漏掉未标记的秘密，也无法识别截图中的密码。详见[过滤实现](../src/clipboard/history.rs)。
- **复制敏感内容前**，运行 `ses open clipboard`。如果仍在采集，按 F2 停止采集和传输并清空 SES 历史。若已在隐私模式，请保持现状。用 `ses stats` 确认 `clipboard.privacy` 为 true、`clipboard.listening` 为 false。再按 F2 从空历史恢复记录。F3 清空历史后继续采集。仅关闭面板不会停止记录。
- 保持模块启用时，手工暂停状态在重载后保留。设 `clipboard.privacy = true` 可在重启后以暂停状态开始，设 `modules.clipboard = false` 可完全禁用捕获。更改剪贴板设置、断开连接、禁用模块或退出也会丢弃历史。

清空历史会释放由 SES 提供的选择区内容。其他应用、剪贴板管理器和已经粘贴的副本不受 SES 控制。SES 在释放最后一个引用时会清零存放剪贴板原文等数据的缓冲区，但不能保证抹除所有副本、显示缓冲区、交换页或崩溃转储。可查阅[选择区所有权](../src/clipboard/wayland.rs)和[传输处理](../src/clipboard/transfer.rs)。

## 通知、托盘和应用操作

[通知服务](modules/notifications.zh-CN.md)需要显式启用，会在会话总线上申请 `org.freedesktop.Notifications`。名称已被占用时，原服务继续持有。名称释放后 SES 可能取得它。只有实际送达 SES 的通知才进入[内存存储](../src/backend/native/notifications/store.rs)。活动通知和历史合计默认最多 50 条。

弹窗消失后通知仍可能有效。非临时通知过期后进入历史，不再提供可执行的操作。临时通知过期后移除。可逐条关闭或清空列表。失去服务名称或退出时会丢弃全部记录。**免打扰和 `popups = false` 只阻止弹窗，仍会接收通知并保留历史。** 若不想接管通知，请关闭 `modules.notifications`。

应用名、图标和通知文本由其他客户端提供，不能仅凭这些标识判断来源。触发通知操作会向发送方发信号。[托盘](modules/tray.zh-CN.md)图标或菜单操作也可能向所属应用发送请求。执行操作前请核对来源。不要分享含有隐私内容的面板截图。

## 配置、外部命令和持久化数据

安装前请审阅配置改动、符号链接及引用文件。配置改动可能自动载入，改变服务策略、启用采集或指定终端程序。确保配置的写入权限受自己控制。不要在 TOML、模板或命令行中填写密码。

- 匹配字体时可能调用 `fc-match`。[启动器](modules/launcher.zh-CN.md)读取已安装的 XDG 桌面条目。直接启动时将 `Exec` 解析为独立参数，也可以通过 D-Bus 激活应用或 Desktop Action。搜索词不会变成命令或作为参数传入。桌面条目本身仍可以指定 Shell 或其他任意可执行程序。
- 确认桌面条目、`PATH`、`launcher.terminal` 参数列表和会话环境可信。启动器检查桌面文件的属主，拒绝所有人可写的文件，并在启动前复核文件元数据。这些检查不提供程序沙箱。用户服务内启动应用时可能调用 `systemd-run`，绝对路径的 `SES_SYSTEMD_RUN` 可改用其他执行程序。详见[程序执行](../src/launcher/exec.rs)和[服务处理](../src/launcher/service.rs)。
- 默认情况下，成功启动应用后可能更新 `$XDG_STATE_HOME/ses/launcher.json`，通常为 `~/.local/state/ses/launcher.json`。[排序记录](../src/launcher/history.rs)最多保存 512 个桌面条目 ID、启动次数和相对顺序，不含搜索词、参数和时间戳。SES 以仅属主可访问的权限创建文件，遇到不安全或繁忙的状态文件时跳过更新。设置 `launcher.history = false` 停止读取和记录，已有文件仍保留。要清除时请先停止相关实例，确认状态目录后只移除这个文件。
- 离线渲染写入 PNG，主题导出写入标准输出。模板只替换命名颜色，不执行命令。交给其他应用前应先审阅生成的配置，接收方可能按自己的语法执行命令。服务日志、应用数据和自行重定向或导出的文件按各自的规则保留。

## 本地 IPC 权限

[CLI 与 IPC 指南](integration/cli.zh-CN.md)介绍了以 `0700` 权限创建的 `$XDG_RUNTIME_DIR/ses-DISPLAY`。请保持该目录私有。数据报控制套接字依赖文件系统权限，事件流还会检查对端 UID。显示名用来区分实例，**使用同一账号且有访问权限的进程都能发出命令**。没有按应用单独授权的机制。不要转发任何一个套接字。

客户端可以打开面板、让信息显示在屏幕上、重载选定配置、退出 SES、观察服务状态，也可以在允许写入时调用支持的硬件按键操作，包括切换麦克风静音。客户端不能直接获取剪贴板内容、通知正文、网络名称或凭据，也不能传入命令行、批准提示或直接请求关机。打开的面板仍可能展示隐私信息。

## 网络、蓝牙和认证

系统总线、NetworkManager、BlueZ 和本地策略共同决定访问权限。需要会话授权代理时，请保留可信的代理。不要为了让禁用的操作可用而以 root 运行 SES 或放宽系统权限。[网络和蓝牙](modules/radios.zh-CN.md)说明了支持的操作和可用性检查方式。

- `services.externalAgents`、`services.networkAgent` 和 `services.bluetoothAgent` 均默认为 false。第一项允许交给已有代理处理，不会自行启动代理。后两项分别启用 SES 对相应设备操作的临时认证提示。这些设置不会授予系统权限。
- [临时代理](../src/backend/native/agent.rs)要求用户在前台、未锁定的 logind 会话中主动操作。代理会检查服务属主和目标。一次操作的时限为 90 秒，其中单次提示最多等待 60 秒。关闭面板会拒绝待处理的 SES 提示。收到锁定或睡眠信号后会撤销授权。已提交的操作仍有可能完成。
- [键入的敏感信息](../src/backend/native/prompt.rs)在输入框中以掩码显示，保存在短时缓冲区中，通过 D-Bus 返回请求服务。SES 诊断和启动器历史不保存这些信息。传输缓冲区和外部代理不受 SES 控制。遇到意外提示请拒绝。比较配对码时，请核对设备及全部数字后再确认。
- 新 Wi-Fi 连接请求 [NetworkManager 临时存储](https://www.networkmanager.dev/docs/api/latest/gdbus-org.freedesktop.NetworkManager.html)，个人 WPA-PSK 或 SAE 使用[不保存密钥的标记](https://www.networkmanager.dev/docs/api/latest/nm-settings-nmcli.html)。临时连接配置保留到断开为止。[修改已保存连接的自动连接选项或忘记该连接](../src/backend/native/network/edit.rs)会改变 NetworkManager 的持久化状态。
- 配对和信任需要分别决定。SES 退出后，BlueZ 仍可保留配对关系和信任状态。删除配对后可能要重新配对。SES 不申请 [BlueZ 默认代理角色](https://bluez.readthedocs.io/en/latest/agent-api/)，会拒绝与所选操作无关的请求。

## 锁屏和会话操作

**保留可信的锁屏器以及直接调用它的快捷键。** `ses open lock` 只打开确认页。确认后 SES 请求 `Session.Lock`，随后等待最多 3 秒，检查 [logind 的 `LockedHint`](https://www.freedesktop.org/software/systemd/man/latest/org.freedesktop.login1.html)。该状态由会话上报。SES 本身不能保护屏幕、验证密码，也无法证明所有输出都已受到保护。锁定未确认时，请留在电脑旁，使用自己验证过的锁屏器。挂起和恢复时的锁屏行为需独立验证。

[会话菜单](modules/session.zh-CN.md)在锁定、注销、睡眠、休眠、重启和关机前要求确认。[后端](../src/backend/native/session.rs)会复核会话身份、前台状态和 logind 属主。整机操作可能要求认证，仍受系统策略和抑制锁约束。注销直接请求终止会话。**确认前先保存工作。** 若要取消，请在提交前操作。提交后再关面板无法撤回请求。`ses quit` 只退出 SES。

## 安全提交问题报告

1. 尽量用最小配置、模拟数据或离线渲染复现。提供 `ses --version`、构建方式、合成器及版本、后端模式、相关模块设置、预期行为和最短复现步骤。
2. 在本机检查标准输出、标准错误、用户服务日志和截图。配置错误可能包含文件路径、行号和字段名。`ses stats` 可能暴露输出名称、屏幕尺寸、工作区 ID、已打开的面板、播放和静音状态、剪贴板条目数以及当前是否有认证提示。只分享与问题有关的字段。
3. 使用合成数据替换个人路径、账号和主机名、网络标识、地址、设备 ID、窗口标题、消息、封面、剪贴板内容、验证码和凭据。不要附上完整环境变量、原始总线或 Wayland 跟踪记录、历史文件、崩溃转储。
4. 请遵循[贡献指南](../CONTRIBUTING.zh-CN.md)。怀疑存在安全问题时，若维护者提供私密报告渠道，请优先使用。不要将敏感细节或利用方法发到公开议题。
