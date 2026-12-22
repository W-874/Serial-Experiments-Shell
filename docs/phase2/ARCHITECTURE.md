# 原生服务架构

适用于 M2 与 M3。图层布局和增量绘制见[工程说明](../ENGINEERING.md)，命令与设置见[使用手册](../USAGE.md)，服务边界的实测见[验收报告](VALIDATION.md)。

## 一次操作的路径

```text
Wayland 输入 / 本机 CLI
    ↓
Shell 的布局、命中和确认页
    ↓ Command + revision                ↑ State + Health
Backend ── Mock                          │
    └── Native ── 有界命令队列 ── 服务适配器 ── 合并最新快照
                                  │
                    系统总线 / 会话总线 / Pulse / sysfs
```

[Backend](../../src/backend/mod.rs) 负责读状态、提交命令、变更订阅和清理。`--mock` 在创建后端时直接选用 [Mock](../../src/backend/mock.rs)，设备、播放器、会话命令只作用于演示状态。离屏渲染也不连接桌面。真实路径从空的 `State` 开始，不会在服务断开时插入演示项目。`--read-only` 是实例级限制，和配置的只读设置取逻辑或。

[界面](../../src/ui/interaction.rs)处理点击、返回、键盘和确认，[原生页面](../../src/ui/services.rs)读取规范化状态。菜单看不到 D-Bus 对象路径、Pulse 索引或设备地址。相同名字的设备也可能有不同身份。点击时用当前行和目标版本，后端先验证版本，再取自己的目标。设备被拔出或服务换主后清空旧快照并撤销相关手势和确认。仅有电量变化等非身份变动时保留当前操作。

## 订阅与生命周期

- [Wayland 主循环](../../src/wayland/mod.rs)按输出收集 Bar、打开的面板、OSD、显式声明的后台服务和 CLI 的需求。多个输出共用设备状态。顶栏摘要和需要完整列表的面板可以切换。没有顶栏时单开音频无需启动网络、通知或 niri 事件流。
- [Native](../../src/backend/native/mod.rs) 把需求合并到十个提供者。音量与麦克风共享音频服务，会话与锁定共享 logind。每个提供者最多排队八条命令，滑块对同一目标合并到最近的请求，使用局部预览。最终数值来自服务，失败或目标变更时撤销预览。
- [监督器](../../src/backend/native/supervisor.rs)在首个订阅到来时创建服务线程。单线程 Tokio 运行时负责文件描述符、D-Bus 信号、事件截止时间和有界通道。阻塞图像解码等交给受限任务。用户和系统总线各有共享连接，使用唯一所有者过滤服务事件。适配器只在需要时持有引用。
- 更新经合并收件箱与 calloop 的唤醒事件回到 UI。订阅代次隔离旧任务，目标版本隔离同一服务内更换的设备或曲目。关闭模块清理接收中的任务、信号匹配和待发送命令。最后一个订阅释放后撤销监督器。配置失败保留旧设置。
- 服务未启动时监听名称变化。断线重连有退避。logind 可用时监听 `PrepareForSleep(false)`，恢复后重新获取设备状态。命令不随重连重放。取消等待无法撤销已被服务接受的动作。

[状态模型](../../src/backend/model.rs)分开表示能力状态和当前操作。JSON 使用小写开头的名称。

| 状态 | 用户应如何理解 |
|---|---|
| `Disabled` | 模块已关闭或目前没有消费者 |
| `Loading` | 等待首次读取或重建有效目标 |
| `Ready` | 有可用快照，写操作仍取决于能力和权限 |
| `Unsupported` | 缺少对应设备或必要协议 |
| `Unavailable` | 需要的服务、连接或所有权暂时不可用 |
| `Error` | 读取失败或权限不足 |

操作反馈还区分扫描、连接、断开、应用中、成功、拒绝、过期、取消、超时及需要系统认证等状态。读取成功不表示可以修改硬件。单次 `get` 等待首个有效结果，不可用时返回非零退出码。订阅会报告后续状态变化。

## 电源、音频和媒体

| 提供者 | 数据与操作 |
|---|---|
| [UPower](../../src/backend/native/power.rs) | 通过 [DisplayDevice](https://upower.freedesktop.org/docs/UPower.html) 读取系统汇总电量和剩余时间。只统计存在且为系统供电的电池。单节取可信的 Capacity，多节在能量字段齐备时用满充能量总和除以设计能量总和。不把蓝牙电池算入笔记本容量。优先读取电源适配器在线状态，缺失时回退到 OnBattery |
| [电源模式](../../src/backend/native/profiles.rs) | 优先使用 `org.freedesktop.UPower.PowerProfiles`，也支持 `net.hadess.PowerProfiles`。展示服务实际给出的模式和性能受限状态，确认回传的活动模式。无需电池也能独立调用 |
| [背光](../../src/backend/native/backlight.rs) | 枚举 `/sys/class/backlight`，按 raw、platform、firmware 和名称选择一个有效目标。分开读取请求值、实际值和最大值。监听内核设备事件和文件变更。写入前重查目标身份和 logind 所有者，通过 `SetBrightness` 调节。没有设备写权限时也不更改 sysfs 权限 |
| [音频](../../src/backend/native/audio.rs) | 在独立的 libpulse 主循环中[订阅变化](https://www.freedesktop.org/software/pulseaudio/doxygen/subscribe.html)，支持 PulseAudio 和 PipeWire 的 Pulse 兼容服务。跟踪默认输入输出、静音、音量、设备列表和播放流。使用相同的状态响应面板、控制中心、快捷键和 OSD。没有兼容服务器时报告不可用 |
| [媒体](../../src/backend/native/media.rs) | 用户总线动态发现 MPRIS 播放器，按唯一所有者合并别名。近期活动与播放状态决定默认来源，显式选择可固定到播放器退出。按 [Player 能力](https://specifications.freedesktop.org/mpris/latest/Player_Interface.html)启用播放、暂停、上下首和定位，目标曲目变化时丢弃旧定位 |

歌曲进度以单调时钟和播放速率本地推算，用属性变化、Seeked 和重新读取校准。只有播放面板可见且正在播放时才需要进度刷新。暂停或关闭后取消进度时钟，不为动画逐秒向播放器查询。标题、艺术家、专辑及播放器名称不进入通用 IPC。

[专辑封面](../../src/backend/native/art.rs)只接受受支持的本地路径。拒绝远程 URL、符号链接和非常规文件。源文件最多 4 MiB，每边最多 2048 像素，缩略图限制在 256 像素以内。加载结果带有曲目令牌，旧封面不能覆盖新选择。加载失败显示本地图标。

## 无线设备与认证

**NetworkManager**　[网络适配器](../../src/backend/native/network.rs)监听对象和属性变更，区分有线、Wi-Fi 与 VPN 状态。列表按 SSID 和安全能力匹配，避免开放同名热点复用已保存的加密配置。只在用户请求时刷新。面板可读当前 Wi-Fi 的 IPv4、IPv6、网关和 DNS。连接操作通过 [NetworkManager](https://networkmanager.dev/docs/api/latest/gdbus-org.freedesktop.NetworkManager.html) 执行。新网络使用随机 UUID，禁用自动连接，设置 `persist=volatile`。支持开放、个人 PSK、SAE 和 OWE。企业网络应先由系统工具配置。

修改自动连接仅限匹配唯一、权限已允许、能安全原样回写并具有有效版本的配置。用 [Update2 的 version-id](https://github.com/NetworkManager/NetworkManager/blob/main/introspection/org.freedesktop.NetworkManager.Settings.Connection.xml#L202-L208) 拒绝并发改动。不读取已存密码。忘记已保存配置必须再次确认并重查处于非活动状态。Delete 无原子“仍不在使用中”条件，仍有极短并发窗口。取消连接仅尝试撤销可确认为本次请求且仍在激活中的对象，不主动断开原有连接。

**BlueZ**　[蓝牙适配器](../../src/backend/native/bluetooth.rs)使用一个活动控制器和受限的设备列表。按需发现至多约 12 秒，打开设备详情或关闭面板时释放自己的发现会话。改变 [Device1.Trusted](https://github.com/bluez/bluez/blob/master/doc/org.bluez.Device.rst#L288-L298) 需要独立确认。移除仅限未连接的配对。两种修改都在写入前重读适配器和设备，核对地址、类型、连接、配对及相关属性。只有收到成功回复并观察到预期状态才显示成功。蓝牙耳机与音箱的详情可进入音频设备列表，不猜测设备名之间的对应关系。

「配对并连接」等待 [Device1.Pair](https://github.com/bluez/bluez/blob/master/doc/org.bluez.Device.rst) 回复和 Paired 属性。随后重读控制器和设备身份，使用原服务所有者和设备路径调用 Connect。每一步都能在下一次写入前响应取消。仅配对不会调用 Connect。整个流程共用一个限于所选设备的认证代理。配对结束后和手动重连未信任的设备时，代理只处理服务授权，拒绝新的配对码请求。

界面同时检查 Paired、Connected 和 ServicesResolved。主动连接还须收到成功回复或 AlreadyConnected。配对带来的临时链路和连接失败后保留的链路在关闭面板后仍按未确认处理，直到成功重试或链路断开。服务发现不能证明音频路由正确。相关[私有总线测试](../../scripts/phase2/test_bluetooth_pairing.py)在隔离 Sway 中用键盘覆盖确认回调、服务授权、回复乱序、失败重试、身份变化和面板关闭。嵌套 niri 用虚拟鼠标依次点击刷新、设备、配对并连接和数字确认。两种测试都只操作合成设备。

**代理**　内置默认值为关闭。`externalAgents` 将新网络与新配对的认证交给既有系统代理。启用 `networkAgent` 或 `bluetoothAgent` 可单独为对应操作使用 SES 表单。选中的本地代理优先。两者都关闭时仍可控制已保存网络和已配对设备。系统权限认证继续由外部服务处理。

- [代理](../../src/backend/native/agent.rs)只在用户触发的请求期间注册。校验调用方唯一名、方法签名、操作代次、设备路径或临时网络 UUID、SSID 和认证方式。拒绝不匹配的请求。Wi-Fi 不保存密码，也不解析保存和删除凭据的回调正文。
- 蓝牙支持 PIN、数字口令、数字比对、显示、授权和服务授权。使用 [Agent API](https://bluez.readthedocs.io/en/latest/agent-api/) 时不请求替换默认代理。系统可能自动选用第一个注册的代理，回调仍受当前操作约束。取消等待会撤销本地请求，避免用全设备的取消或断开命令影响其他客户端。
- [敏感表单](../../src/backend/native/prompt.rs)只在相关面板内有效，离开、焦点丢失、服务更换和超时会拒绝待处理请求。可编辑的口令按掩码显示。SES 尽量清零临时缓冲，不承诺清除 D-Bus、输入设备或系统内存中的所有副本。不要用协议调试器追踪真实凭据交互。

## 日用模块与依赖

[通知](../phase3/NOTIFICATIONS.md)和[托盘](../phase3/TRAY.md)默认不申请总线服务名。已显式开启的通知接收服务等待空缺，不读取别人的历史。托盘能作为已有 watcher 的显示端。OSD 不依赖通知。独立的[会话管理](../phase3/SESSION.md)只在前台、未锁定且目标未改变时接受确认。无通用 IPC 执行动作。

[启动器](../phase3/LAUNCHER.md)按需在后台索引本地 desktop 文件，执行参数与查询分离。它和[剪贴板](../phase3/CLIPBOARD.md)使用同一套搜索框和 text-input-v3 适配，剪贴板不向输入法提供上下文。剪贴板仅在显式启用、非只读且非模拟时建立独立 Wayland 数据控制连接。[壁纸和 OSD](../phase3/DISPLAY.md)在各输出管理自己的图层。所有角色由[一份配置](../phase3/NIX.md)驱动。

| 分类 | 选择与取舍 |
|---|---|
| 运行时 | 延续 SCTK、wl_shm、tiny-skia、cosmic-text 和 Swash。D-Bus 客户端、服务端及权限代理共用 libdbus、dbus-rs 和 dbus-tokio，避免为每个接口绑定独立总线库。增加了动态库和线程，代价见[测量范围](PERFORMANCE.md) |
| 媒体与输入 | libpulse-binding 沿用 X280 的兼容层，不要求直接链接完整 PipeWire 工具链。共用受限 PNG 与 zune-jpeg 解码，zeroize 用于可清理的缓冲区。没有通用网络图片加载器 |
| 可选集成 | niri IPC、UPower、logind、NetworkManager、BlueZ、MPRIS、功耗模式服务、外部 IME 与锁屏器按需接入。按字体族查找需要 Fontconfig，用户可直接指定字体文件 |
| 开发与测试 | 测试用 Sway、niri、mpv、私有 Pulse 服务、Python、虚拟输入与屏幕捕获工具来自 `.#test`。真实 Fcitx5 为额外的本机可选测试。夹具、字体、壁纸和示例不安装到运行包。完整依赖见[锁定清单](../DEPENDENCIES.md) |

目前没有按服务统计的新增资源实测。保留架构约束和回收断言，集中测量按当前开发计划推迟。
