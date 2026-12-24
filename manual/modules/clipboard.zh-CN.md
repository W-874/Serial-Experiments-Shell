# 剪贴板历史

[English](clipboard.md) · [手册首页](../README.zh-CN.md) · [模块索引](README.zh-CN.md) · [隐私](../security.zh-CN.md) · [快捷键](../integration/compositors.zh-CN.md)

剪贴板历史默认关闭。开启后，SES 会把最近复制的文字和图片保存在内存里。关掉面板或隐藏顶栏后仍会记录。如果已经有常用的剪贴板管理器，可以保持这个模块关闭。

```toml
version = 2
modules.clipboard.enable = true
```

启用后再复制一段文字。SES 会跳过连接时剪贴板里已有的内容。运行 `ses open clipboard`，选中一条记录，再到目标应用里粘贴。SES 会把原内容放回剪贴板并关闭面板，粘贴这一步由你自己完成。

![搜索框、暂停和清空按钮下方选中了一条笔记](../../assets/screenshots/clipboard.png)

把 `"clipboard"` 放进 `layout.right` 或 `layout.control-center`，也可以在合成器里绑定 `ses toggle clipboard`。所有屏幕共用一份历史，隐私模式、过滤和容量都要写在全局的 `modules.clipboard` 下。只在一块屏幕上隐藏按钮仍会继续记录。要在整个会话中停止采集，请在全局写 `modules.clipboard.enable = false`。

## 查找或删除记录

- 输入文字片段进行搜索。搜索忽略大小写，最多用 256 个字符匹配每条记录的前 4096 个字符。查找图片时可以输入 `image`、`PNG` 或 `JPEG`。
- 用滚轮、上下键、Tab 或 Shift+Tab 移动。搜索框为空时，Home 和 End 跳到列表首尾，Page Up 和 Page Down 每次移动七项。
- 点击条目或按 Enter 恢复它。用输入法搜索时，先选定候选字。
- 点击 × 或按 Shift+Delete 删除一条。新记录插到顶部时，原来选中的目标保持不变。
- 从控制中心进入时，点搜索框上方的返回箭头或按 Esc，就能回到控制中心。单独打开剪贴板时，按 Esc 会关闭面板。两种情况下都可以用 `ses close` 直接关掉整个面板。

## 复制敏感信息前暂停

运行 `ses open clipboard` 打开剪贴板。若仍在记录，在面板内按 F2，确认显示“隐私模式 · 已暂停记录”后再复制敏感内容。已暂停时再按 F2 会恢复记录。重新连接时会跳过当时剪贴板里的内容。F3 或垃圾桶按钮会先询问，再按 Enter 或点确认才会清空全部记录。Esc 取消。

`modules.clipboard.privacy` 默认为 `false`。如果希望每次启动都先暂停，最多保留 20 条记录、占用 4 MiB，可以这样写。

```toml
version = 2
layout.right = ["clipboard", "audio", "control-center"]
modules.clipboard.enable = true
modules.clipboard.privacy = true
modules.clipboard.historyLimit = 20
modules.clipboard.maxBytes = 4194304
modules.clipboard.filterSensitive = true
modules.clipboard.shortNumberFilter = "otp"
```

清空历史会释放由 SES 提供的剪贴板内容，其他应用正在提供的内容和其他管理器的历史不会被抹掉。恢复的内容也可能被其他管理器再次记录。共享屏幕时，面板上的预览可能被他人看到。使用 text-input-v3 时，SES 不会把剪贴板搜索框的上下文交给输入法，但输入法仍能看到正在输入的文字。

## 过滤规则

复制来源提供的 MIME 类型里，带有可识别的敏感标记（例如密码管理器的提示）或 SES 自身来源标记时，整次复制都会跳过。这条规则在读取内容前执行，始终有效。

`filterSensitive` 默认开启。它会从收到的文本里查找密码赋值、私钥、带提示文字的验证码、含凭据的网址和单独出现的 13–19 位数字。过滤可能漏掉敏感内容，也可能误判普通文本。图片里的敏感信息不会被识别。

`shortNumberFilter` 仅在 `filterSensitive` 开启时生效。单独出现的号码可以包含 ASCII 数字、空格和连字符，去掉首尾空白后不超过 32 字节。有效的 `YYYY-MM-DD` 日期例外。

| 取值 | 跳过哪些数字 |
| --- | --- |
| `"strict"`（默认） | 4–8 位 |
| `"otp"` | 6 位或 8 位，因此会保留 `8080` |
| `"off"` | 不按短号码过滤，其他规则仍生效 |

## 容量限制

`historyLimit` 默认 50 条，可设为 1–200。`maxBytes` 默认 16 MiB，可设为 65536–67108864 字节。内容、标签、搜索数据和缩略图都算在内，解码时可能临时占用更多内存。完全重复的记录会移到最前面，空间不够时先删除最旧的记录。

一次复制只保留一种格式，依次优先选择 PNG、JPEG 和 UTF-8 文本。文本上限 1 MiB，图片上限 8 MiB、每边 4096 像素、总计 8,388,608 像素。历史容量设得更小时，符合格式限制的内容也可能放不下。新的复制会取消尚未完成的读取。同时最多接收一项、发出八项，每次传输限时五秒。

历史只存在内存里，断线重连和普通重载都会保留。缩小容量时先删最旧的条目。更改敏感内容过滤策略、关闭模块或退出进程会清空历史。

## 列表一直是空的

`ses stats` 中的 `clipboard` 提供 `status`、`listening`、`privacy` 和 `count`。IPC 没有读取记录、暂停、清空或恢复的命令。可以清掉搜索词，在监听期间重新复制普通文字。空内容、格式无效、命中过滤规则或过大的内容会跳过。

- 出现 `unsupported` 时，在 `wayland-info` 中找 `ext_data_control_manager_v1`（优先）或 `zwlr_data_control_manager_v1`。合成器至少需要提供其中一个。
- `unavailable` 可能与输入席位或显示连接有关。SES 需要另建一个 Wayland 连接，`WAYLAND_DISPLAY` 要么是套接字绝对路径，要么是绝对路径 `XDG_RUNTIME_DIR` 下的单个名称。预先打开的 `WAYLAND_SOCKET` 无法复用。重连间隔为 1–60 秒。
- 只读模式下，面板和监听都会停用。SES 只记录合成器提供的第一个输入席位的常规剪贴板，不读取常用于中键粘贴的主选择区。
