# 通知与勿扰模式

[English](notifications.md) · [手册首页](../README.zh-CN.md) · [模块索引](README.zh-CN.md) · [信息中心](panels.zh-CN.md) · [与其他桌面组件共用](../getting-started/migration.zh-CN.md)

要让 SES 接收通知，打开通知模块即可。隐藏顶栏时也能接收。如果想继续用原有的通知程序，就保持默认的关闭状态。

```toml
[modules]
notifications = true
```

同一条会话总线上只能有一个程序接收桌面通知，即使用了多台显示器也一样。已有通知程序时，SES 会等待它退出，等服务名空出来后再接管。原来的历史记录不会导入。只读模式下通知服务关闭。

![下载完成的通知中有一个查看按钮](../../assets/screenshots/notification.png)

## 通知历史

点击时钟或运行 `ses open notifications` 查看最近的消息。快捷键可以绑定 `ses toggle notifications`。通知没有可直接放进 `bar.right` 的独立按钮。

最新的消息排在前面。列表最多显示四行，在信息中心播放器下方时最多显示两行。低优先级通知用次要文字色，紧急通知用危险色。

- 点击一行或弹窗文字查看详情。在列表上滚动，或用 Tab、Shift+Tab、上下键选中一行后按 Page Up 或 Page Down 翻页。
- 应用提供默认操作时可以选择**打开**，也可以选择其他具名按钮。按 Enter 或空格执行选中操作，按 Esc 返回。弹窗不会抢走键盘焦点。
- Delete 删除选中行。也可以在详情里点**移除**，或点击弹窗的关闭按钮。垃圾桶按钮（**清空通知**）会移除全部消息，包括仍然有效的通知。只关闭面板会保留列表。

名称和按钮都来自发送通知的应用。点击按钮可能直接在应用中执行操作。弹窗最多显示两个具名操作，详情最多显示八个。执行后通常会移除消息。应用标为 `resident` 的消息会保留，只关闭弹窗。

点击弹窗正文会打开通知面板。处理完消息后，如果仍显示通知历史，按 Esc 就能关闭。`timeoutMs` 只控制弹窗的显示时间。

普通通知到期后会保留文字，按钮消失。临时通知（`transient`）到期、应用撤回消息或手动移除时都不会留下记录。`historyLimit` 默认为 50 条，有效和已过期的记录合计可设为 1–200 条。超出时先删最旧的过期记录，再删最旧的有效记录。调低上限会立即生效。记录只保存在内存里，停用服务、失去服务名或退出 SES 后会清空。

## 勿扰模式与弹窗时长

做演示时，可以让 SES 启动后就进入勿扰模式，少保留一些历史。点击月亮按钮（**勿扰**），或选中后按 Enter，可以恢复弹窗。

```toml
[modules]
notifications = true

[notifications]
historyLimit = 15
timeoutMs = 3500
quiet = true
popups = true
```

`quiet` 默认关闭。切换时会关闭当前弹窗，恢复后不会补发错过的弹窗。手动选择会保留到通知服务重启，或热重载时配置里的 `quiet` 值发生变化为止。

如果只想保留历史，把默认开启的 `popups` 改为 `false`。两种方式都会隐藏弹窗，包括紧急通知。打开面板时，旁人仍然可以看到历史记录。

`timeoutMs` 默认 5000 毫秒，可设为 500–60000。弹窗最多显示这么久，如果消息提前过期，弹窗也会提前消失。修改只影响新消息。按钮能保留多久取决于应用请求的有效期。

| 应用请求的有效期 | 过期时间 |
| --- | --- |
| `-1` | 普通通知按 `timeoutMs` 过期，紧急通知和 `resident` 通知保持有效 |
| `0` | 保持有效，直到移除或撤回 |
| 正数 | 指定毫秒数后过期 |

## 没看到弹窗

SES 只显示最新一条弹窗，位置在当前活动屏幕右上角、顶栏下方。弹窗放不下或会发生重叠时可能跳过。信息中心、通知、会话、锁屏、剪贴板、网络、蓝牙面板以及确认框也可能挡住弹窗。可以关闭面板，到历史里找这条消息。

装有 libnotify 时，可以给自己发一条提醒。以下命令适用于 sh、Bash、zsh 和 fish。

```sh
notify-send -t 2000 'Reminder' 'Take a break'
ses open notifications
```

如果历史也是空的，`busctl --user status org.freedesktop.Notifications` 可以查到哪个程序占用了服务名。SES 需要连接[本机会话总线](../integration/environment.zh-CN.md)，并有权在 `/org/freedesktop/Notifications` 接收调用。`ses get notifications --json` 和 `ses subscribe notifications --json` 会返回 `count`（含已过期消息）、`active`、`quiet` 和 `popup`。待显示的弹窗也可能因空间不足而跳过。[IPC 订阅主题](../integration/ipc.zh-CN.md)不包含消息内容和操作键，也不提供执行操作、清空记录或切换勿扰模式的命令。

## 应用支持

SES 支持 freedesktop Notifications 1.3 的 `body` 和 `actions`，显示纯文本，忽略应用提供的图标路径、图片数据和网址。应用名、摘要和正文的上限分别为 96、256 和 512 个字符。

只有原来的发送连接可以替换或撤回仍然有效的通知 ID。文字相同但没有指定替换 ID 的消息会另起一条记录。执行操作会向原连接发送 `ActionInvoked`。消息被替换或过期时，正在查看的详情可能失效。大量通知一起到达时，SES 会合并更新，队列已满时可能返回 `LimitsExceeded`。
