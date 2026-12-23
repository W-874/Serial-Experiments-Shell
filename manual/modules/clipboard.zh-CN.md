# 剪贴板历史与隐私

[English](./clipboard.md) · [模块](./README.zh-CN.md) · [配置](../configuration/README.zh-CN.md) · [CLI 与 IPC](../integration/cli.zh-CN.md)

## 剪贴板历史

**默认关闭。** SES 可以在内存中保留最近复制的文字和图片，供你重新放回剪贴板粘贴。启用后，只要没有开启隐私模式，关闭面板也会继续在后台记录。若想交给其他剪贴板管理器处理，请保持 `modules.clipboard = false`。隐藏顶栏按钮不会停止记录。

### 使用条件与首次复制

请使用原生、可写模式的 SES 守护进程。模拟模式和只读模式（`--read-only` 或 `services.readOnly = true`）都会禁用面板和监听。合成器必须允许建立第二条 Wayland 连接，并提供 `ext_data_control_manager_v1`（优先）或 `zwlr_data_control_manager_v1`。SES 只监听合成器公布的第一个 seat 的常规剪贴板，忽略通常用于中键粘贴的主选择区（primary selection）。同一守护进程管理的所有输出共享一份历史。

需要指定 `WAYLAND_DISPLAY`，可以是套接字绝对路径，也可以是绝对路径 `XDG_RUNTIME_DIR` 下的单个名称。预先打开的 `WAYLAND_SOCKET` 无法复用。无需单独的剪贴板服务或额外提权。

```toml
[modules]
clipboard = true
```

重载后，在 `ses stats` 中确认 `clipboard.listening` 为真。用编辑器复制一段无敏感信息的文字，例如 **blue notebook**，再在同一显示会话打开面板。

```sh
ses stats
ses open clipboard
```

每次建立连接时，SES 都会跳过剪贴板原有的内容，恢复记录时也一样。可将 `ses toggle clipboard` 绑定到合成器快捷键，或在控制中心点击自动收纳的剪贴板入口。将 `"clipboard"` 加入 `bar.right` 可直接从顶栏打开。

| 任务 | 鼠标与键盘 |
|---|---|
| 查找 | 输入连续的一段文字，用 Backspace 修改。搜索忽略大小写，最多用 256 个查询字符匹配文本的前 4096 个字符。查找图片可输入 `image`、`PNG` 或 `JPEG`。 |
| 移动 | 使用滚轮、↑/↓ 或 Shift+Tab/Tab。Home/End 跳到首尾，Page Up/Down 每次移动七项。 |
| 恢复记录 | 点击记录，或在输入法完成上屏后按 Enter。SES 将原始数据放回剪贴板并关闭面板。然后请在目标应用内粘贴。 |
| 删除 | 点击该行的 ×，或选中后按 Delete。垃圾桶按钮或 F3 会清空全部历史，即使当前有搜索条件。清空后仍继续记录。 |
| 离开 | Esc 返回或关闭，`ses close` 关闭面板。两者都不会暂停记录。 |

## 剪贴板隐私

**复制敏感内容前请先暂停记录。** 点击面板中的锁或按 F2。进入隐私模式后，SES 停止监听线程、取消传输并清空自身的历史记录。在 `ses stats` 的 `clipboard` 对象中可确认 `"privacy": true` 和 `"listening": false`。再按 F2 会从空列表开始记录。`clipboard.privacy` 默认为 `false`，启用模块时即开始记录。只要模块保持启用，手动暂停状态就会在重载后保留。如果希望重启后也从暂停状态开始，可使用以下配置。

```toml
[bar]
right = ["clipboard", "audio", "control-center"]

[modules]
clipboard = true

[clipboard]
privacy = true
historyLimit = 20
maxBytes = 4194304
filterSensitive = true
shortNumberFilter = "otp"
```

清空历史时，SES 会释放自己正在提供的剪贴板内容。它无法清除其他应用当前提供的内容或其他管理器保存的副本。其他管理器也可能捕获你恢复的内容并存入各自的历史。共享屏幕时，预览可能泄露信息。使用 Wayland text-input-v3 时，SES 不会把剪贴板搜索框的上下文发送给输入法，但输入法仍可看到你正在输入的内容。

### 过滤规则

- 请求数据前，SES 会先检查来源应用声明的 MIME 名称。如果识别到密码管理器提示等敏感标记，或 SES 自己的来源标记，始终跳过本次提供的全部数据。
- `filterSensitive` 默认为 `true`。收到文本后，SES 会检查密码赋值、私钥、带标签的验证码、URL 中的凭据以及单独出现的 13–19 位数字等特征。它不会识别图片中的敏感信息。这些启发式规则可能漏掉机密，也可能误拦普通文本。
- `shortNumberFilter` 仅在开启 `filterSensitive` 时生效。对单独出现的数字串（去掉首尾空白后不超过 32 字节，仅含 ASCII 数字、空格和连字符），默认的 `"strict"` 拦截 4–8 位数字，`"otp"` 拦截 6 位或 8 位数字，`"off"` 只关闭这一条规则。有效的 `YYYY-MM-DD` 日期不受影响。上例允许记录 `8080`，仍会拦截单独出现的六位验证码。

### 存储与诊断

`historyLimit` 默认 50 条（范围 1–200）。`maxBytes` 默认 16777216 字节（范围 65536–67108864），包含原始数据、标签、搜索数据和缩略图。超出上限时优先移除最早的记录。完全相同的记录会移到最前。此上限仅针对存储的内容，图片解码过程及守护进程其他部分还会占用额外内存。

- 每次只保留一种格式，按 PNG、JPEG、UTF-8 文本的顺序选择。文本单条上限 1 MiB，图片单张上限 8 MiB，单边不超过 4096 像素，总像素不超过 8,388,608。若配置的容量较小，即使解码成功也可能无法保存。
- 监听线程由事件驱动，同时支持一次读取和最多八次发送，每次传输限时五秒。新内容会取消尚未完成的读取。修改剪贴板设置、断开连接、禁用模块或退出时均会丢弃历史。SES 不会将剪贴板历史写入文件。
- `ses stats` 的 `clipboard` 对象提供状态、隐私模式、监听状态和数量。剪贴板没有可用的 `get` 或 `subscribe` 数据主题，CLI 也没有暂停、清空或恢复记录的命令。

| 现象 | 检查与恢复 |
|---|---|
| `unsupported` | 检查合成器是否提供上述任一数据控制接口，安装了 `wayland-info` 时可用它查看。两者都没有时，请关闭历史记录。 |
| `unavailable` | 检查显示套接字名称和 seat。临时断开后自动重试，间隔从 1 秒逐步延长到 60 秒。若使用预先打开的连接，请改用具名显示连接重新启动守护进程。 |
| 列表为空或缺少记录 | 检查 `privacy` 和 `listening`，清除搜索条件后重新复制普通文本。超出限制、被过滤、为空或格式无效的内容可能被直接跳过。 |
