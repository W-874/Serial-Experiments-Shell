# 应用启动器与桌面操作

[English](./launcher.md) · [模块](./README.zh-CN.md) · [配置](../configuration/README.zh-CN.md) · [CLI 与 IPC](../integration/cli.zh-CN.md)

## 应用启动器

**默认开启。** 点击顶栏左侧的启动器即可搜索已安装的应用。启动器可以与其他启动器共存，无需额外的索引服务。若只想使用合成器快捷键，可从 `bar.left` 中移除 `"launcher"`。设置 `modules.launcher = false` 可同时禁用按钮和面板。

以下最小配置显式写出了默认值。在只读模式（`--read-only` 或 `services.readOnly = true`）中可以浏览原生索引，启动应用需要可写模式。模拟模式只显示占位提示，既不读取已安装的应用，也不会启动程序。

```toml
[modules]
launcher = true
```

可将 `ses toggle launcher` 绑定到合成器全局快捷键。要检查启动器的运行状态，请在同一显示会话中运行以下命令。

```sh
ses open launcher
ses stats
```

`launcher` 对象报告 `loading`、`launching`、结果数量 `count`、当前选择的索引 `selected`、已打开的操作列表长度 `actions` 和错误标志 `error`。原生启动器未打开时此项为 `null`。`ses close` 关闭面板，已提交的启动请求仍可能完成。IPC 没有启动器观察主题，也没有按名称运行程序或操作的命令。

### 搜索与启动

1. 输入应用名、桌面文件 ID、通用名、关键词或说明中的部分文字。SES 同时匹配本地化名称和原名，忽略大小写，并将全角 ASCII 字符转为半角。例如，`vs` 可以匹配 **Video Studio**。每个搜索词都要匹配，名称完全相同的结果排在最前。输入框最多容纳 512 个 UTF-8 字节。查询超过 256 个字符或 16 个词时不显示结果。
2. 用滚轮或 ↑/↓ 移动，Home/End 跳到首尾，Page Up/Down 每次移动七项。Backspace 删除上一个字素。点击一行的主体或按 Enter 启动应用。成功后面板关闭。按 Esc 关闭面板，不会提交新的启动请求。
3. 中文输入需要支持 text-input-v3 的合成器和可信的 Wayland 输入法，例如 Fcitx5 配合 Rime。先将带下划线的预编辑文字上屏，再按 Enter 启动应用。只有已上屏的文字参与筛选。输入法可以接收启动器查询文本作为上下文。

### 哪些应用会出现

每次打开时，SES 都会在工作线程中重新建立索引。它先扫描 `$XDG_DATA_HOME`（通常为 `~/.local/share`）下的 `applications/`，再扫描 `$XDG_DATA_DIRS`（默认为 `/usr/local/share:/usr/share`）中各绝对路径下的同名目录。每个桌面文件 ID 以最先找到的文件为准，即使文件被隐藏或无效。子目录中文件的 ID 由相对路径中的斜杠替换为连字符得到。

SES 需要有权读取 UTF-8 编码的普通 `.desktop` 文件。文件必须属于当前用户或 root，且不能允许所有人写入。SES 会检查 `Type=Application`、`Name`、可见性字段（`Hidden`、`NoDisplay`、`OnlyShowIn`、`NotShowIn`）、`XDG_CURRENT_DESKTOP` 和可选的 `TryExec`。语言环境依次取自 `LC_ALL`、`LC_MESSAGES` 和 `LANG`。非空的 `Path` 必须是绝对路径。无法读取或无效的条目会被跳过。索引最多收录 4096 个应用，每个文件最大 256 KiB，目录数、读取总量和命令总量也有限制。当前选择附近的图标分批加载，缺失时显示通用图标。关闭面板后释放索引和图标缓存。

## 桌面操作（Desktop Actions）

应用可以提供新建窗口等操作。**桌面操作随启动器一起启用**，只有已安装的桌面文件声明了操作才会显示。SES 没有单独的操作配置列表。点击行末的右箭头、右键点击该行主体，或选中应用后按 Tab 或 → 即可查看。用滚轮或 ↑/↓ 选择后按 Enter，也可直接点击操作。点击顶部返回区域或按 ←、Backspace 或 Esc 可回到原来的搜索结果。

例如，安装 Foot 后，以下桌面文件可提供一个具名操作。这是 XDG 桌面文件格式，应与 SES 的 TOML 配置分开。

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

SES 根据 `Actions` 列出的顺序，最多接受 24 个不同的有效操作。每个 ID 只能包含 ASCII 字母、数字或连字符，并须有名称和目标均有效的同名 `[Desktop Action ID]` 分组。分组缺失或操作无效时会跳过。操作没有图标时使用应用图标。

### 启动方式

- **直接启动。** SES 将 `Exec` 解析为程序参数，按绝对路径或守护进程 `PATH` 中的绝对目录查找程序，并检查执行权限。支持展开 `%c`、`%k`、`%i` 和 `%%` 等桌面文件字段码。不会为 `%f`、`%F`、`%u` 或 `%U` 提供文件或 URL。没有隐式 Shell 展开，搜索文字也不会成为命令行参数。
- **D-Bus 激活。** 设置 `DBusActivatable=true` 时，SES 会在本地会话总线上调用 `org.freedesktop.Application.Activate`，或将操作 ID 传给 `ActivateAction`。去掉扩展名后的文件名必须是有效的总线名称。SES 仅接受 `DBUS_SESSION_BUS_ADDRESS` 中的单个本地 `unix:` 地址，未设置时尝试 `$XDG_RUNTIME_DIR/bus`。调用失败或等待回复超过五秒时会提示错误。SES 不会再通过 `Exec` 重试。
- **用户服务。** 如果检测到自身由 systemd 用户服务启动，SES 会通过 `systemd-run --user` 将直接启动的应用放在独立的服务单元中。显式设置 `SES_SYSTEMD_RUN` 也会使用该方式，其值必须是绝对路径。请求失败后不会在本地重复执行。除此之外，SES 可直接启动程序，无需 systemd。

桌面文件及其中的操作可以用你的权限执行程序。请只安装可信的桌面文件并选用可信的终端命令。SES 在启动前会重新检查文件元数据。若文件已变化，请重新打开启动器。

## 终端选择与使用历史

如果希望对 `Terminal=true` 的直接启动条目使用 Foot，并停止读取和更新使用历史，可采用以下配置。[终端示例](../../examples/configs/terminal.toml) 还包含服务设置。

```toml
[modules]
launcher = true

[launcher]
terminal = ["foot", "--"]
history = false
```

- `launcher.terminal` 是终端命令的参数前缀，应包含终端所需的执行选项。最多提供 32 个字符串，每个最多 4096 字节，不能含控制字符。第一项必须是程序名或绝对路径，不能含 `=`。默认值 `[]` 会依次查找 `xdg-terminal-exec`、`foot`、`alacritty`、`kitty`、`wezterm`、`gnome-terminal`、`konsole` 和 `xterm`。
- `launcher.history` 默认为 `true`。应用和桌面操作的成功启动都计入同一个桌面文件 ID。空查询或匹配分数相同时，先按使用次数和最近使用顺序排序，再按名称和 ID 排序。SES 在 `$XDG_STATE_HOME/ses/launcher.json`（通常为 `~/.local/state/ses/launcher.json`）中保存最多 512 个 ID、次数及相对顺序。这些信息可以反映应用使用习惯。文件中不含查询、命令行参数或时间戳。禁用历史后，已有文件仍会保留。

## 常见问题

| 现象 | 检查与恢复 |
|---|---|
| 找不到应用或操作 | 安装后重新打开启动器。检查守护进程的 XDG 路径、可见性规则、用户目录中的覆盖文件和 `TryExec`。确认操作 ID 与分组名称完全匹配。上次扫描尚未结束时，请等它完成后重新打开。 |
| 点击后面板仍然打开并报错 | 检查只读模式、执行权限、`Path`、终端及相应的 D-Bus 或用户服务。超时后，请先确认应用是否已启动，再决定是否重试。 |
| 排序始终不变 | 检查 `history` 和文件所有权。SES 会跳过不安全或正在写入的状态文件，应用仍可启动。状态目录应属于当前用户，且组和其他用户不能写入，历史文件则应仅限所有者访问。 |
