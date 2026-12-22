# 通知服务

SES 默认沿用桌面的通知服务。只需要信息中心的日历或播放器时，保留这个默认值即可。要让 SES 在会话总线空闲时接收通知，在配置中显式启用模块。

```toml
[modules]
notifications = true

[notifications]
historyLimit = 50
timeoutMs = 5000
quiet = false
popups = true
```

如果已有 `[modules]`，把开关加入原表。省略开关、设为 `false`、使用 `--mock` 或 `--read-only` 均不会申请通知服务名。模块独立于 Bar 和信息中心的开合。禁用模块时释放总线名，清空内存中的历史。

## 与其他桌面共存

会话中只有一个 `org.freedesktop.Notifications`。DMS、mako 等已占用时，SES 隐藏信息中心的通知区，保留其他可用内容。`ses stats` 的 `services.notifications.status` 在等待已有服务退出或总线不可用时为 `unavailable`。SES 无法读取其他服务的历史。

SES 先监听所有者变化，再查询当前所有者。只在空闲时发送 [RequestName](https://dbus.freedesktop.org/doc/dbus-specification.html#bus-messages-request-name)，仅指定 `DO_NOT_QUEUE`。这能避免抢占和排队，也能处理多个服务同时启动的情况。原服务退出后，仍启用的 SES 会重新申请。接管成功后状态为 `ready`。要一直由其他服务处理通知，请保留默认设置。

## 日常操作

- 用 `ses open notifications` 打开通知列表，或用 `ses open hub` 同时查看日历和可用的播放器。关闭面板可用 `Escape` 或 `ses close`。
- 点击月亮切换勿扰，点击垃圾桶清空。勿扰关闭当前弹窗并抑制新弹窗，仍接收通知。关闭勿扰时不会重放历史。临时切换只在当前服务实例生效，配置中的 `quiet` 给出初始值。
- 点击弹窗正文查看详情，点击右上角关闭按钮移除。弹窗最多列出两个具名动作。详情页提供客户端声明的默认动作、具名动作和移除选项。
- 在通知列表中用 `Tab` 选择通知、`Return` 查看详情、`Delete` 移除。通知被替换、撤回或过期时，旧的操作目标失效，避免误操作新通知。

## 优先级配色

弹窗根据应用传入的 [urgency 字节](https://specifications.freedesktop.org/notification/latest/urgency-levels.html)给铃铛和标题着色。低优先级使用主题的 `secondary`，普通使用 `accent`，紧急使用 `danger`。默认主题依次为灰色、蓝色和红色。标题为空时，正文沿用标题颜色。没有优先级或值无效时按普通通知处理。

通知历史和详情保留优先级。历史列表中，普通通知的图标沿用主题强调色，标题沿用次要文字颜色。键盘选中行继续使用主题的反色。替换通知以最新一次的优先级为准，过期记录保留最后一次配色。优先级不会添加文字、改变图标或绕过勿扰。

## 生命周期与边界

`historyLimit` 可设为 1 到 200，计入活动通知和已过期的记录。超出上限时先淘汰最早的过期记录，否则淘汰最早的活动通知。历史只在内存中保留，总线断开或服务退出后清空。调整上限和弹窗设置可以热重载。

`timeoutMs` 可设为 500 到 60000。按[通知协议](https://specifications.freedesktop.org/notification/latest/protocol.html)，客户端传入正数时按该毫秒数过期，传入 0 时保留到显式关闭或容量淘汰，传入 -1 时采用服务默认值。默认超时不自动关闭[紧急通知](https://specifications.freedesktop.org/notification/latest/urgency-levels.html)或常驻通知。屏幕上只保留最新的一个弹窗，展示时间最多为 `timeoutMs`。弹窗消失后仍可从信息中心查看记录。

已过期记录不可执行动作。[提示字段](https://specifications.freedesktop.org/notification/latest/hints.html)中的 `transient` 使通知在过期时直接移除，`resident` 使通知在执行动作后保留。关闭原因依次为 1 过期、2 用户移除、3 发送方撤回、4 容量淘汰等其他原因。

服务提供 `body` 和 `actions` 两项能力。正文按纯文本显示，忽略图像、链接、声音和文件路径，不执行通知内容。应用名、标题、正文和动作标签分别最多保留 96、256、512 和 80 个字符。单条通知最多解析 32 组动作和 64 个提示，最多展示 8 个具名动作。动作标识最多 128 字节。待处理调用最多 32 个，超出时返回 D-Bus 错误。

动作和关闭信号只发给原始客户端连接。只有同一连接可以替换或撤回活动通知，因此用另一个进程重新运行 `notify-send` 不能修改上一进程的通知。`ses stats` 仅提供数量、开关、弹窗状态及服务健康信息。通知正文、动作标识和发送者地址不会进入诊断输出。

## 隔离验证

在仓库根目录执行以下命令。集成测试自行启动临时会话总线和无头 Sway，使用合成通知与虚拟输入，不依赖当前桌面的通知服务。

```sh
nix develop .#test -c cargo test --locked --lib backend::native::notifications
nix develop .#test -c cargo build --locked --bin ses --example test-seat
nix develop .#test -c python3 scripts/phase3/test_notifications.py --binary target/debug/ses --shots renders/m3/notifications
```
