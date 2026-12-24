# 通知与勿扰模式

[English](notifications.md) · [手册首页](../README.zh-CN.md) · [模块索引](README.zh-CN.md) · [信息中心](panels.zh-CN.md) · [与其他桌面组件共用](../getting-started/migration.zh-CN.md)

要从顶栏的铃铛直接打开通知历史，可以这样写。隐藏顶栏后仍能接收通知。想继续用原来的通知程序，就保持这个模块关闭。

```toml
version = 2
layout.right = ["notifications"]
```

同一条会话总线上只能有一个程序接收桌面通知，即使用了多台显示器也一样。已有通知程序时，SES 会等待它退出，等服务名空出来后再接管。原来的历史记录不会导入。只读模式下通知服务关闭。

![下载完成的通知中有一个查看按钮](../../assets/screenshots/notification.png)

## 通知历史

点击铃铛或运行 `ses open notifications`。铃铛旁的小方块表示有未读消息，带斜线的铃铛表示勿扰。打开通知中心或在时钟面板查看通知，就会标为已读并收起当前弹窗。想放进控制中心，用 `layout.control-center = ["notifications"]`。快捷键可以绑定 `ses toggle notifications`。

想回到一条消息，点击通知正文，或用 Tab 选中正文后按 Enter。应用提供了默认操作时，SES 会执行它，例如打开对应的会话或下载文件。只想看全文，就点时间旁的箭头。通知中心、时钟面板和弹窗里的操作相同。

如果通知提供的应用 ID 能匹配本机安装的图形应用，点击左上角的图标可以打开应用。默认操作缺失或已失效时，点击正文也会打开这个应用，具体打开哪个页面由应用决定。找不到可用的操作或应用时，点击正文只展开或收起文字。点击 × 移除这一条，垃圾桶清空全部历史。

应用提供的按钮直接显示在正文下面。弹窗里放不下时点“更多”。操作后通常会移除消息，应用标为 `resident` 的通知会留在历史里。应用退出后，原来的按钮失效。

默认最多同时显示 3 条弹窗，可把 `maxVisible` 设为 1 到 6。多出的通知按顺序排队，鼠标悬停时暂停计时。弹窗不会抢走键盘焦点。历史里可用 Tab 选中按钮，Enter 执行，Delete 删除选中项，Page Up 和 Page Down 翻页。

普通通知到期后会保留文字，按钮消失。临时通知（`transient`）到期、应用撤回消息或手动移除时都不会留下记录。`historyLimit` 限制已过期的记录，默认 50 条，可设为 1–200 条。调低它会保留仍然有效的通知。所有通知合计最多 200 条，优先淘汰最早过期的记录。停用服务、失去总线名称或退出 SES 后会清空内存中的列表。

## 勿扰模式与弹窗时长

做演示时，可以让 SES 启动后就进入勿扰模式，少保留一些历史。点击月亮按钮（**勿扰**），或选中后按 Enter，可以恢复弹窗。

```toml
version = 2
modules.notifications.enable = true
modules.notifications.historyLimit = 15
modules.notifications.timeoutMs = 3500
modules.notifications.maxVisible = 3
modules.notifications.quiet = true
modules.notifications.popups = true
```

`quiet` 默认关闭。切换时会关闭当前弹窗，恢复后不会补发错过的弹窗。手动选择会保留到通知服务重启，或热重载时配置里的 `quiet` 值发生变化为止。

如果只想保留历史，把默认开启的 `popups` 改为 `false`。两种方式都会隐藏弹窗，包括紧急通知。打开面板时，旁人仍然可以看到历史记录。

`timeoutMs` 默认 5000 毫秒，可设为 500–60000。弹窗最多显示这么久，如果消息提前过期，弹窗也会提前消失。修改只影响新消息。应用使用默认时长时，带操作的普通通知在弹窗消失后仍可点击。应用撤回通知、断开连接或明确设置了过期时间时，原操作会失效。

| 应用请求的有效期 | 过期时间 |
| --- | --- |
| `-1` | 紧急通知、`resident` 通知和带操作的非临时通知保持有效，其余按 `timeoutMs` 过期 |
| `0` | 保持有效，直到移除或撤回 |
| 正数 | 指定毫秒数后过期 |

## 没看到弹窗

多条弹窗会在活动屏幕右上角的顶栏下方依次排列。弹窗放不下或会发生重叠时可能跳过。信息中心、通知、会话、锁屏、剪贴板、网络、蓝牙面板以及确认框也可能挡住弹窗。可以关闭面板，到历史里找这条消息。

装有 libnotify 时，可以给自己发一条提醒。以下命令适用于 sh、Bash、zsh 和 fish。

```sh
notify-send -t 2000 'Reminder' 'Take a break'
ses open notifications
```

如果历史也是空的，`busctl --user status org.freedesktop.Notifications` 可以查到哪个程序占用了服务名。SES 需要连接[本机会话总线](../integration/environment.zh-CN.md)，并有权在 `/org/freedesktop/Notifications` 接收调用。`ses get notifications --json` 和 `ses subscribe notifications --json` 会返回 `count`（含已过期消息）、`active`、`unread`、`quiet` 和 `popup`。待显示的弹窗也可能因空间不足而跳过。[IPC 订阅主题](../integration/ipc.zh-CN.md)不包含消息内容和操作键，也不提供执行操作、清空记录或切换勿扰模式的命令。

## 应用支持

SES 支持 freedesktop Notifications 1.3 的 `body` 和 `actions`，显示纯文本，支持主题图标、操作图标和有大小限制的内嵌缩略图，忽略外部图片路径和网址。应用名、摘要和正文的上限分别为 96、256 和 512 个字符。

只有原来的发送连接可以替换或撤回仍然有效的通知 ID。文字相同但没有指定替换 ID 的消息会另起一条记录。执行操作会向原连接发送 `ActionInvoked`。更新消息时旧按钮立即失效。大量通知一起到达时，SES 会合并更新，队列已满时可能返回 `LimitsExceeded`。
