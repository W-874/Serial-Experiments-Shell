# 应用启动器

运行 `ses open launcher` 打开启动器。输入应用名、关键词或有序字符片段，按 Enter 启动当前项。上下键选择，Home 和 End 跳到两端，Page Up 和 Page Down 翻页。Tab 或向右键进入应用操作，向左键或 Esc 返回列表。列表中按 Esc 关闭。

## 快捷键

在支持 layer-shell 的 Wayland 会话中，启动 SES 并启用 `modules.launcher`，再把合成器的快捷键绑定到 `ses toggle launcher`。按一次打开，再按一次收起。只想打开可用 `ses open launcher`。关闭顶栏后两条命令仍有效。

以下示例使用 Super + 空格。已有同键绑定时，替换原来的命令，避免同时唤起两个启动器。

| 合成器 | 绑定 |
|---|---|
| niri 的 [`binds`](bindings.kdl) 块 | `Mod+Space repeat=false { spawn "ses" "toggle" "launcher"; }` |
| Sway 配置 | `bindsym --no-repeat Mod4+space exec ses toggle launcher` |
| 其他支持自定义快捷键的合成器 | 将命令设为 `ses toggle launcher`。若使用参数数组则传入 `["ses", "toggle", "launcher"]` |

快捷键由合成器管理。绑定和守护进程应使用相同的 `XDG_RUNTIME_DIR` 与 `WAYLAND_DISPLAY`。若合成器的 `PATH` 中没有 `ses`，将命令首项换成可执行文件的绝对路径。直接使用[独立面板示例](../../examples/standalone.toml)时，先把其中的 `launcher = false` 改为 `true`。

## 配置

```toml
[modules]
launcher = true

[launcher]
terminal = ["foot", "--"]
history = true
```

`terminal` 是完整的终端参数前缀，包含终端所需的执行选项。用 Alacritty 时可以写 `["alacritty", "-e"]`。留空或设为 `[]` 时依次查找 xdg-terminal-exec、foot、alacritty、kitty、wezterm、gnome-terminal、konsole、xterm。找不到终端时保留面板并提示错误。普通应用无需终端。

设为 `modules.launcher = false` 可关闭模块。只读模式允许搜索，禁止启动。模拟模式不索引本机应用。

## 索引与匹配

每次打开时在后台读取应用列表。按 [XDG 基础目录规范](https://specifications.freedesktop.org/basedir/latest/) 从 `$XDG_DATA_HOME/applications` 开始，再按 `$XDG_DATA_DIRS` 的顺序查找各自的 `applications` 目录。默认用户目录为 `~/.local/share`，默认系统目录为 `/usr/local/share` 和 `/usr/share`。支持 Nix 配置中的符号链接，按设备号和 inode 避免重复遍历。

采用 [Desktop Entry 规范](https://specifications.freedesktop.org/desktop-entry/latest-single/) 的应用 ID、可见性和本地化规则。子目录分隔符换成连字符后组成 ID，优先级高的文件先占用 ID。因此用户目录里的 `Hidden=true` 可以屏蔽系统条目。仅显示 `Type=Application`，检查 `NoDisplay`、`OnlyShowIn`、`NotShowIn`、`XDG_CURRENT_DESKTOP` 及 `TryExec`。支持 `Name`、`GenericName`、`Comment`、`Keywords` 和 `Icon` 的本地化值。语言依次取自 `LC_ALL`、`LC_MESSAGES`、`LANG`，去除编码后按地区和修饰符逐级回退。

支持中文连续或跳字匹配、英文大小写折叠、全角 ASCII 及多词交集。搜索同时使用本地化名称和原始名称。完整名称优先，其后考虑前缀、单词边界、子串、按顺序出现的字符和关键词。空查询和相关度相同的条目按成功启动次数、最近使用顺序、名称、ID 排序。

## 启动边界

选中应用或附加操作后，等待响应期间列表保持原位。重复点击或按 Enter 不会再次提交。启动成功后面板自动收起，失败时保留搜索内容并显示原因。

- 文件须为当前用户或 root 所有的普通文件，且不可全局写入。选中后核对设备、inode、大小与状态变更时间。文件被修改时提示重新打开。
- 按 [Exec 规则](https://specifications.freedesktop.org/desktop-entry/latest/exec-variables.html) 解析双引号和转义。`%c`、`%k`、`%i`、`%%` 只展开一次。启动器没有文件或网址输入，移除相应的占位符和弃用字段。未知字段码、非法引号、相对程序路径及相对工作目录会使该启动项失效。
- 只有 `Actions` 声明并具有有效操作组的动作可用。对 `DBusActivatable=true` 的应用，通过本机会话总线发送 [Activate 或 ActivateAction](https://specifications.freedesktop.org/desktop-entry/latest/dbus.html)。当前使用空的平台参数。超时或拒绝时报告错误，不重试执行 `Exec`。
- 常规应用直接传递参数数组。查询文本只用于匹配，不进入执行参数。应用条目和终端配置本身具有运行程序的能力，应仅安装可信来源的条目。明确配置的程序仍可自行解释其参数。
- 成功表示系统已创建进程或应用已确认总线请求。SES 不追踪应用随后是否正常运行。子进程使用独立进程组，标准流连接空设备。所有子进程共用一个按需启动的回收线程，最后一个退出后释放。支持 pidfd 的内核使用事件等待，缺少 pidfd 时才启用低频检查。

## 应用图标

启动器与托盘共享[图标主题查找](TRAY.md#图标与资源)。本地桌面项还可通过绝对路径指向 PNG、JPEG 或 SVG。Desktop Action 未声明图标时沿用应用图标。解析和缩放在后台完成，只请求当前页的缩略图。图标缺失时保留应用名称和通用启动器图标。

要在当前桌面只读检查已声明图标的覆盖率，可以运行 `cargo test --locked --lib icons::tests::local_icon_coverage -- --exact --ignored --nocapture`。请使用与 SES 相同的 XDG 环境。检查忽略启动历史，只报告数量，不启动应用。

## 隐私与资源限制

`history` 默认开启。仅在成功启动后写入 `$XDG_STATE_HOME/ses/launcher.json`，默认位于 `~/.local/state/ses/`。文件权限为 0600，最多保留 512 个最近使用的桌面 ID、次数和相对顺序。该文件可以反映应用使用情况。关闭历史后跳过读取和写入，保留已有文件。要清除记录，可关闭历史后删除此文件。查询、执行参数和具体启动时间不会写入历史。

每次扫描最多处理 64 个搜索根、512 个目录、12 层子目录、16384 个路径项和 4096 个可见应用。单文件上限 256 KiB，输入总上限 32 MiB，解析后的直接执行参数预算 16 MiB。每个条目最多 24 个操作。查询上限 256 个字符和 16 个词。

## 隔离验证

在测试开发环境中构建调试版 SES 和 `test-seat` 示例后执行以下命令。

```sh
python3 scripts/phase3/test_launcher.py --binary target/debug/ses --shots renders/m3/launcher
```

测试使用独立 Sway、临时数据目录、私有会话总线和记录参数的测试程序。它检查键盘和指针操作、本地图标、启动参数、总线激活、历史文件保护和子进程回收，并覆盖空目录、只读、模拟及禁用状态。这组测试的中文字符由虚拟键盘直接生成。

## 中文输入

支持合成器的 text-input-v3。启动器只在搜索框获得键盘焦点时启用输入法。预编辑串与已提交的检索词分开，候选上屏才改变搜索结果。切换到其他页面或关闭编辑器会释放输入法。剪贴板的搜索词不作为上下文发给输入法，网络密码和配对码页面不启用这个接口。输入法仍会收到编辑时的按键，请使用可信的输入法。没有相应协议时仍可用普通键盘输入。

在 `nix develop .#test` 中先构建 `cargo build --locked --examples` 和 `cargo build --locked --release`。以下第一条使用测试对端覆盖 UTF-8 替换、页面切换、焦点释放及剪贴板隐私。后两条可选，需要系统上已经可用的 Fcitx5、同目录的 fcitx5-remote、Rime 插件、朙月拼音简化字方案和 Wayland 前端。

```sh
python3 scripts/phase3/test_ime.py
python3 scripts/phase3/test_fcitx.py --fcitx "$(command -v fcitx5)" --shots renders/fcitx-sway
python3 scripts/phase3/test_fcitx.py --fcitx "$(command -v fcitx5)" --nested --shots renders/fcitx-niri
```

实际在 Sway 及其内嵌的 niri 中验证了 Fcitx5 5.1.23 和 Rime 5.1.16。测试新建会话总线、显示、用户目录、词库和五个中文桌面项，等待 Rime 初次部署完成。固定键码输入 nihao 时列表仍有五项，选中“你好”只剩两项，连续两次退格依次恢复三项和五项。该测试不会复用登录会话的输入法或应用索引。
