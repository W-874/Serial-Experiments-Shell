# 通知服务、历史记录与勿扰模式

[English](./notifications.md) · [模块](./README.zh-CN.md) · [配置](../configuration/README.zh-CN.md) · [CLI 与 IPC](../integration/cli.zh-CN.md)

## 通知服务

**默认关闭。** 如果想让 SES 接收当前会话内应用发来的桌面通知，请启用该模块。隐藏顶栏后服务仍能运行。最小配置如下，保存后重载 SES。

```toml
[modules]
notifications = true
```

使用原生模式的守护进程，确保它可以访问会话 D-Bus。SES 仅接受 `DBUS_SESSION_BUS_ADDRESS` 中的单个本地 `unix:` 地址，未设置时尝试 `$XDG_RUNTIME_DIR/bus`。SES 需要有权申请 `org.freedesktop.Notifications` 名称并在 `/org/freedesktop/Notifications` 接收调用。无需 root 权限。只读模式（`--read-only` 或 `services.readOnly = true`）不提供这项服务，模拟模式使用示例通知。

同一条会话总线上的多个显示会话也只能有一个通知服务。如果已有服务占用该名称，SES 会保留原服务，报告 `unavailable` 并监听名称释放事件。原服务退出后，SES 可能接管通知。如果希望其他 Shell 始终负责通知，请保持 `modules.notifications = false`。SES 无法导入其他服务的历史记录。

SES 按 freedesktop Notifications 1.3 声明支持 `body` 和 `actions`。内容按纯文本显示，忽略应用提供的图标路径、图片数据和 URL。应用名、标题和正文分别最多保留 96、256 和 512 个字符。应用名和按钮文字均由发送方提供，请先判断来源是否可信。点击操作会向原连接发送 `ActionInvoked`，可能触发应用中的实际操作。只有原连接可以替换或撤回仍有效的通知 ID。未指定替换 ID 时，相同消息也会分别记录。

### 验证接收

在守护进程所在的显示会话中运行 `ses get notifications --json`，确认 `mode` 为 `native` 且 `status` 为 `ready`。关闭信息中心。如果安装了 libnotify 的 `notify-send` 工具，可按默认设置做以下测试。预期会短暂显示弹窗，随后打开的历史列表中仍能读到已过期的通知。

```sh
notify-send -t 2000 'SES test' 'Open history after two seconds'
sleep 3
ses open notifications
```

可将 `ses toggle notifications` 绑定到合成器快捷键。`ses close` 只关闭面板。`ses subscribe notifications --json` 可持续观察变化。服务就绪后，`count` 包含已过期的记录，`active` 是仍有效的通知数，`quiet` 表示勿扰状态，`popup` 表示当前有待显示的弹窗，屏幕空间不足时仍可能看不到。本地 IPC 主题不提供消息内容或操作键。CLI 没有执行通知操作、清空记录或切换勿扰的命令。

## 通知历史

点击时钟打开信息中心，或用 `ses open notifications` 单独打开列表。`notifications` 不能直接放进顶栏数组。新通知排在前面。列表一次最多显示四条，信息中心同时显示播放器时为两条。低优先级通知使用次要颜色，紧急通知使用危险状态色。

- **鼠标。** 在列表上滚动，点击记录或弹窗文字查看详情。通知仍有效且应用提供了默认操作时，可点击**打开**，也可选择其他操作。详情页最多显示八个具名操作，弹窗最多显示两个。执行操作后通常会移除该条通知，带有 `resident` 标记的通知只关闭弹窗并保留记录。
- **键盘。** 在面板内用 Tab、Shift+Tab 或 ↑/↓ 移动焦点。选中记录后用 Page Up/Down 滚动，按 Enter 或空格激活当前控件，按 Esc 返回或关闭。弹窗不会获取键盘焦点。
- **移除。** 在选中的记录上按 Delete，点击详情页中的**移除**，或点弹窗关闭按钮。垃圾桶按钮（**清空通知**）会清空整个列表，包括仍有效的通知。这些操作无法撤销。关闭面板会保留列表。

只有在 SES 持有服务名称期间，历史记录才会保留在内存中。普通通知过期后仍可阅读，但无法再执行操作。带 `transient` 标记的通知过期后会消失，撤回或手动移除的通知也不留记录。`notifications.historyLimit` 默认 50 条（范围 1–200），有效和过期通知合并计数。超出上限时优先移除最早的过期记录，必要时再移除最早的有效通知。调低上限会立即生效。禁用服务、失去名称所有权或退出 SES 都会丢弃列表。

## 勿扰模式与弹窗时间

演示时，可以默认开启勿扰并缩短历史列表。需要恢复弹窗时，点击月亮按钮（**勿扰**）即可。

```toml
[modules]
notifications = true

[notifications]
historyLimit = 15
timeoutMs = 3500
quiet = true
popups = true
```

- `quiet` 默认为 `false`。点击月亮按钮或选中后按 Enter 即可切换，同时关闭当前弹窗。关闭勿扰不会补发此前未显示的弹窗。重载时若配置中的 `quiet` 值发生变化，会覆盖临时选择。重新启动服务时按配置初始化。
- `popups` 默认为 `true`。设置为 `false` 后即使关闭勿扰，也只记录历史。两种设置都能阻止所有级别的弹窗，包括紧急通知。两者都不会停止接收通知，也不会隐藏屏幕上的历史记录。共享屏幕前请先清空列表。
- `timeoutMs` 默认 5000 毫秒（范围 500–60000）。客户端传入 `-1` 时，普通通知按此时间过期，紧急通知或带 `resident` 标记的通知保持有效。传入 `0` 表示永不过期，正数则指定有效期，单位为毫秒。弹窗最多显示 `timeoutMs`，若通知提前过期也会提前消失。修改此设置只影响新提交的通知。

SES 仅在活动输出的右上方、顶栏下方显示最新弹窗。服务等待总线事件和下一次到期时间，通过有界队列和批量更新限制消息集中到达时的开销。队列已满时会以 `LimitsExceeded` 拒绝调用。

## 常见问题

| 现象 | 检查与恢复 |
|---|---|
| 信息中心缺少通知区 | 单独打开通知面板，并用 `ses stats` 确认模式。检查会话总线权限和当前服务所有者。安装了 busctl 时可用 `busctl --user status org.freedesktop.Notifications`。在会话启动配置中只选一个通知服务，然后确认状态为 `ready`。 |
| 历史增加却没有弹窗 | 检查两个开关。关闭信息中心、通知、电源、锁定、剪贴板、网络或蓝牙面板，并处理待确认的提示。弹窗与面板重叠或空间不足时也不会显示。重新发送测试通知。 |
| 详情页关闭或按钮消失 | 过期、替换或新通知都可能使当前选择失效。重新打开该条记录并确认通知仍有效。SES 会拒绝已失效的操作。 |
