# 剪贴板历史

默认关闭。需要记录时，在 `~/.config/ses/config.toml` 中显式启用模块。已有 `[modules]` 时，把开关加入原表。

```toml
[modules]
clipboard = true

[clipboard]
privacy = false
historyLimit = 50
maxBytes = 16777216
filterSensitive = true
```

启用后只记录接下来复制的内容。打开和关闭面板不会改变监听状态。禁用模块、使用 `--mock`、`--read-only` 或设置 `[services]` 的 `readOnly = true` 时，SES 不启动剪贴板监听线程，也不能打开这个面板。

## 选择与删除

运行 `ses open clipboard`，直接输入即可搜索。文本搜索忽略大小写，匹配每条文本的前 4096 个字符。图片可以按 `图片`、`image`、`PNG`、`JPEG` 或尺寸搜索。

- 用方向键、`Home` 和 `End` 选择，按 `Return` 或点击条目把原始内容放回剪贴板并关闭面板。再到目标应用中粘贴。按 `Escape` 关闭面板。
- 按 `Delete` 或点击行尾的叉删除一条。按 `F3` 或点击顶部垃圾桶清空全部历史，包括未匹配搜索的条目。
- 按 `F2` 或点击顶部锁形按钮进入隐私模式，清空记录、取消传输并断开监听。再次操作恢复监听。启用、恢复时均跳过当前剪贴板内容。要让 SES 启动时暂停记录，设 `privacy = true`。

只有显式选择条目才会接管普通剪贴板。相同格式和字节的条目会移到首位，保留原始换行或图像文件内容。删除正在由 SES 提供的条目会释放这次选择。其他应用提供的当前剪贴板不受清空历史影响。

## 隐私和容量

历史仅保存在内存中。退出、禁用、修改 `[clipboard]` 设置或丢失监听连接会清空历史。模块保持启用时，手动开启的隐私模式会跨配置重载保留。禁用再启用或重新启动 SES 时按配置初始化。内容和搜索词不会写入历史文件或 `ses stats`。后者的 `clipboard` 字段只提供服务状态、监听和隐私开关、条目与图片数量、匹配数和选中位置。

带有 `x-kde-passwordManagerHint` 等敏感标记时，SES 跳过整个复制事件，不请求数据。设置 `filterSensitive = false` 只会关闭文本启发式过滤，带标记的内容仍会跳过。默认过滤会尝试识别验证码、口令字段、私钥、令牌和含凭据的链接。普通数字也可能被误判。没有标记的敏感文本和图片仍有可能进入历史。复制敏感内容前请先开启隐私模式。隐私模式只控制 SES，无法清除其他剪贴板管理器的记录，也不能保证进程、显示缓冲或系统交换区中的所有副本都被擦除。

`historyLimit` 可设为 1 到 200。总预算 `maxBytes` 可设为 65536 到 67108864 字节，计入原始内容、预览标签、搜索文本和缩略图。超过任一上限时淘汰最早的记录。预算只针对历史，图像解码、界面渲染和传输需要额外的临时内存。

单条 UTF-8 文本最多 1 MiB，PNG 或 JPEG 最多 8 MiB，均受总预算限制。图片单边不超过 4096 像素，总像素数不超过 8388608。每次复制只取一种支持的格式，优先 PNG，其次 JPEG，然后是纯文本。格式无效、超限或传输超过 5 秒时丢弃该项。

## Wayland 与隔离验证

SES 在单独的 Wayland 连接上监听首个座席的普通剪贴板，优先使用 `ext-data-control-v1`，也支持 `zwlr-data-control-v1`。不读取鼠标选中的主选择区。需要显式命名的 `WAYLAND_DISPLAY`，无法复用预先打开的 `WAYLAND_SOCKET`。合成器未提供协议时状态为 `unsupported`，连接失败时为 `unavailable`。监听由事件驱动，空闲时没有周期性读取。

以下测试使用临时目录中的无头 Sway、虚拟输入和合成内容。脚本在操作前检查套接字所在目录及合成器。测试用的 `wl-copy` 和 `wl-paste` 来自测试环境，运行 SES 本身无需这两个命令。

第一轮验证文本、PNG 和 JPEG 的逐字节恢复、搜索、删除、容量淘汰、敏感标记、隐私切换和禁用后的监听退出。第二轮使用独立的无头 Sway，只为剪贴板线程转发一条连接。测试先隐藏注册表中的 `ext` 管理器，验证通过 `zwlr` 记录文本和图片、恢复文本，再同时隐藏两个管理器，验证状态为 `unsupported` 且线程退出。转发器检查实际隐藏的名称，并在连接结束时关闭描述符。

```sh
nix develop .#test -c cargo test --locked --lib clipboard::tests
nix develop .#test -c cargo build --locked --bin ses --example test-seat
nix develop .#test -c python3 scripts/phase3/test_clipboard.py --binary target/debug/ses --shots renders/m3/clipboard
```
