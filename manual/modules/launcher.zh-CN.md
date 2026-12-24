# 应用启动器

[English](launcher.md) · [手册首页](../README.zh-CN.md) · [模块索引](README.zh-CN.md) · [快捷键](../integration/compositors.zh-CN.md) · [环境变量](../integration/environment.zh-CN.md)

点击启动器，输入应用名的一部分，按 Enter 启动。如果只想用快捷键，设 `modules.launcher.enable = true`，把 `"launcher"` 加入 `layout.hidden`，再在合成器里绑定 `ses toggle launcher`。只读模式下只能搜索。

## 搜索和启动

可以搜索本地化名称、原名、桌面条目 ID、通用名称、关键词和描述。搜索忽略大小写，也会把全角 ASCII 字符转成半角。首字母也能匹配，例如输入 `vs` 可以找到 *Video Studio*。所有搜索词都要匹配，名称完全相同的应用排在最前。

- 滚动滚轮或按上下键移动。搜索框为空时，Home 和 End 跳到列表首尾，Page Up 和 Page Down 每次移动七项。
- Backspace 删除前一个字符及其组合符号。输入框最多容纳 512 字节的 UTF-8 文本。超过 256 个字符或 16 个搜索词时不会显示结果。
- 点击一行的主体或按 Enter 启动应用。启动成功后面板会关闭。按 Esc 关闭面板不会提交新的请求，先前发出的请求仍可能完成。

左右键移动光标，按住 Ctrl 按词移动，按住 Shift 选择。Home 和 End 跳到行首和行尾。双击选词，也可以拖动选择。Ctrl+A/C/X/V 分别用于全选、复制、剪切和粘贴。剪贴板搜索也能这样编辑。复制和粘贴无需开启历史记录。

## 输入法

合成器支持 text-input-v3 时，可以使用 Fcitx5 搭配 Rime 等 Wayland 输入法。带下划线的部分还在输入法中，选定候选字后才会筛选结果。选好字再按 Enter 启动应用。输入法可以读取搜索框里的上下文。

| 输入 `lan` | 选中「蓝」后 |
| --- | --- |
| ![拼音下面有下划线，仍显示五个应用](../../assets/screenshots/ime-preedit.png) | ![列表缩小到两个匹配的中文名称](../../assets/screenshots/ime-commit.png) |

## 桌面操作

有些应用提供新建窗口之类的附加操作（Desktop Actions）。点击右侧箭头、右键点击应用，或选中应用后按 Tab。用滚轮或方向键选中操作，按 Enter 执行。点击返回标题，或按左方向键、Backspace、Esc 回到原来的搜索结果。

这些操作来自应用的 `.desktop` 文件。例如，安装 Foot 后可以使用下面这个桌面条目。它属于桌面条目文件，和 SES 的配置分开存放。

```ini
[Desktop Entry]
Type=Application
Name=Foot
TryExec=foot
Exec=foot
Actions=NewWindow;

[Desktop Action NewWindow]
Name=New window
Exec=foot
```

SES 按 `Actions` 列表顺序读取最多 24 个互不重复的有效操作。ID 可以包含 ASCII 字母、数字和连字符。每项都需要同名的 `[Desktop Action ID]` 分组、名称和有效的执行目标。无效项会跳过。操作没有自己的图标时沿用应用图标。

## 终端与使用记录

标有 `Terminal=true` 的应用需要已安装的终端。下面的配置使用 Foot，同时关闭使用记录。更完整的例子见 [terminal.toml](../../examples/configs/terminal.toml)。

```toml
version = 2
modules.launcher.terminal = ["foot", "--"]
modules.launcher.history = false
```

`terminal` 是放在应用命令之前的参数列表，需要包含终端要求的执行选项。默认值 `[]` 会依次尝试 `xdg-terminal-exec`、`foot`、`alacritty`、`kitty`、`wezterm`、`gnome-terminal`、`konsole` 和 `xterm`。最多可以写 32 个参数，每项不超过 4096 字节，不能带控制字符。第一项为程序名或绝对路径，不能包含 `=`。

使用记录默认开启。成功启动应用或执行桌面操作，都会记在应用的桌面条目 ID 下。搜索框为空或匹配程度相同时，先按使用频率和最近使用顺序排列，再按名称和 ID 排列。`$XDG_STATE_HOME/ses/launcher.json` 最多保存 512 个 ID、次数和相对顺序，通常位于 `~/.local/state/ses/launcher.json`。文件不记录查询词、参数或时间戳。关闭后停止读写。运行 `ses launcher clear-history` 可以清除 SES 自己的排序记录，无需启动后台。重新打开启动器即可看到变化。文件被占用或权限不安全时会跳过。文件只供本人读写，所在目录归当前用户所有，其他人和用户组不能写入。

## 搜不到应用

安装或移除应用后，重新打开启动器。应用目录没有变化时，SES 可以复用上一次的索引。如果单独安装了之前缺失的 `TryExec` 程序，等一分钟再打开启动器，SES 会重新检查。索引过大或无法监听变化时，下次打开会重新扫描。图标在选中项附近分批加载，缺失时显示通用图标。

SES 先找 `$XDG_DATA_HOME`（通常为 `~/.local/share`）下的 `applications/`，再找 `$XDG_DATA_DIRS` 中各绝对路径（默认为 `/usr/local/share:/usr/share`）下的同名目录。相同 ID 只采用第一个文件，即使该文件隐藏或无效。因此用户目录里的副本可能挡住系统条目。子目录路径中的斜杠会在 ID 里变为连字符。

桌面条目需要是可读的普通 UTF-8 文件，归当前用户或 root 所有，不能允许所有人写入。SES 会检查 `Type=Application`、`Name`、`Hidden`、`NoDisplay`、`OnlyShowIn`、`NotShowIn`、`XDG_CURRENT_DESKTOP` 和可选的 `TryExec`。`Path` 非空时必须为绝对路径。语言按 `LC_ALL`、`LC_MESSAGES`、`LANG` 的顺序选择。最多收录 4096 个应用，每个文件不超过 256 KiB。扫描目录、输入总量和命令也有上限。

## 找到了却打不开

桌面条目和终端命令都以当前用户的权限运行。SES 在启动前还会核对文件信息，编辑过条目后可以重新打开启动器。

- 使用 `Exec` 时，SES 检查执行权限，按绝对路径或自身 `PATH` 中的绝对目录查找程序。支持展开 `%c`、`%k`、`%i` 和 `%%`。不会给 `%f`、`%F`、`%u` 或 `%U` 传入文件或网址。命令不经 Shell 展开，搜索词也不会传给应用。
- 设置了 `DBusActivatable=true` 时，去掉扩展名的文件名必须是有效的总线名称。SES 调用 `org.freedesktop.Application.Activate`，或带操作 ID 调用 `ActivateAction`。会话总线地址只接受单个本机 `unix:` 地址，未设置时尝试 `$XDG_RUNTIME_DIR/bus`。如果无法连接本地总线，或服务、方法不存在，SES 可以用同一条目的有效 `Exec` 命令启动。遇到拒绝或超时不会重复启动。
- 由 [systemd 用户服务](../integration/nix.zh-CN.md)运行时，SES 会通过 `systemd-run --user` 在独立的应用单元里执行直接启动的命令。把 `SES_SYSTEMD_RUN` 设为绝对路径也会选用这种方式。失败后不会再脱离 systemd 重试。其他情况下可以直接启动应用。

面板打开时，`ses stats` 的 `launcher` 中有 `loading`、`launching`、`count`、`selected`、`actions` 和 `error`。面板关闭后该项为 `null`。IPC 不接受要启动的程序名，也没有应用启动器的订阅主题。
