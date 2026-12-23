# 系统托盘

[English](./tray.md) · [模块](./README.zh-CN.md) · [配置](../configuration/README.zh-CN.md) · [CLI 与 IPC](../integration/cli.zh-CN.md)

托盘显示运行中的应用发布的状态图标和菜单。**默认关闭。** 只有原生、可写模式的守护进程可以托管托盘项，只读模式（`--read-only` 或 `services.readOnly = true`）和模拟模式下不可用。托盘与[桌面通知](./notifications.zh-CN.md)彼此独立。

## 启用与放置

若只想在顶栏右侧显示托盘，可采用以下最小配置，然后打开一个提供 StatusNotifierItem 的应用。没有符合条件的托盘项时，托盘不占用空间。数组会替换整个区域的内容，请一并写入要保留的其他按钮。

```toml
[modules]
tray = true

[bar]
right = ["tray"]
```

下例在默认顶栏上最多显示四个应用图标。在 `DP-1` 上，托盘则收进控制中心。请用 `ses stats` 中的实际输出名称替换 `DP-1`。

```toml
[modules]
tray = true

[tray]
maxItems = 4

[bar]
right = ["tray", "audio", "control-center"]

[outputs."DP-1"]
right = ["audio", "control-center"]

[controlCenter]
autoCollect = true
order = ["tray"]
```

- `tray.maxItems` 默认为 64（整数，范围 1–64），限制每条顶栏直接显示的应用图标数。其他应用收进右箭头标记的**更多应用**列表。按上例配置且有五个托盘项时，宽度足够的顶栏会显示四个图标和一个箭头。
- 每格占 28 个逻辑像素。顶栏较窄时会折叠更多图标，可能只显示箭头，甚至完全隐藏托盘。如果没有排除托盘，控制中心可以收纳未在顶栏显示的托盘。顶栏已显示托盘时，即使将其固定在控制中心也不会重复显示。每个输出独立计算布局。
- 只要启用模块，即使隐藏顶栏，后台托管仍会运行。设置 `modules.tray = false` 可停止托管。

## 会话总线与共存

SES 需要能够访问会话 D-Bus，申请并注册托管方名称，以及调用发布托盘项的应用。无需 root 权限。SES 仅接受 `DBUS_SESSION_BUS_ADDRESS` 中的单个本地 `unix:` 地址，未设置时尝试 `$XDG_RUNTIME_DIR/bus`。SES 在 `/StatusNotifierWatcher` 上先查找 `org.kde.StatusNotifierWatcher`，再查找 `org.freedesktop.StatusNotifierWatcher`，并向找到的第一个现有服务注册。若两者均不存在，SES 会尝试同时提供这两个名称，不会替换其他所有者。

多个托管方可能显示相同的应用。如果希望只由其他面板显示托盘，请保持本模块关闭。如果 SES 同时提供 watcher 服务，禁用模块也会释放 watcher 名称，应用可能需要重新注册。SES 支持 KDE 和 freedesktop 的 StatusNotifierItem 接口及 `com.canonical.dbusmenu`（DBusMenu）。仅支持旧式 XEmbed 的图标需要另行处理。

## 图标与菜单操作

将指针悬停在顶栏图标上可查看标题。SES 会隐藏 `Passive` 状态的托盘项，并在 `NeedsAttention` 状态的图标下方画线。缺少可用图片时，改为显示标题的第一个非空白字符。

| 任务 | 操作 |
|---|---|
| 打开菜单 | 对提供 DBusMenu 的图标单击左键或右键，再次点击同一图标可关闭。点击折叠箭头查看其余应用。 |
| 操作没有 DBusMenu 的托盘项 | 左键发送 `Activate`，若 `ItemIsMenu` 要求显示菜单则改为请求上下文菜单。右键发送 `ContextMenu`。实际响应取决于应用。Wayland 不提供全局指针位置，SES 发送的坐标为 (0, 0)。 |
| 发送应用特定的操作 | 中键发送 `SecondaryActivate`。在托盘项上滚动滚轮会发送垂直 `Scroll`，在折叠列表中的应用行上也是如此。应用可能忽略这两种请求。 |
| 浏览面板 | 用 ↑/↓ 或 Tab/Shift+Tab 移动焦点，Home/End 跳到首尾，Enter 或空格激活。→ 请求选中应用的菜单或打开子菜单。也可点击有文字的菜单项。禁用项无法激活。 |
| 切换或退出菜单 | 打开顶栏可见图标的菜单后，如有多个带菜单的可见图标，Page Up/Down 可循环切换。← 或 Esc 返回上一级，折叠项可返回列表，其他情况下关闭菜单。顶部有返回区域时也可点击。 |

## CLI 与 IPC

```sh
ses get tray --json
ses open tray
ses close
```

就绪时，`count` 统计托盘项数量，包含折叠项，排除 `Passive` 项。`attention` 和 `icons` 分别统计需要关注的项目和已有图片的项目。`menu`、`entries` 和 `canBack` 描述当前 DBusMenu。可用 `ses subscribe tray --json` 持续观察变化。报告不包含标题和菜单文字。IPC 不提供执行任意菜单项的命令。

如果目标输出有折叠项，`ses open tray` 会打开折叠列表。否则优先打开第一个提供 DBusMenu 的应用菜单。若都未提供，SES 会请求第一个应用显示上下文菜单，此时 SES 自己的面板可能保持关闭。没有托盘项时，打开请求会返回 `unavailable`。可将 `ses toggle tray` 绑定到合成器快捷键，也可追加 `--output DP-1` 指定输出。

## 隐私、开销与故障排查

标题、图标和菜单文字都来自应用，共享屏幕时可能暴露活动信息。选择菜单项会向应用发送真实操作。SES 将托盘项与其总线所有者关联，并丢弃已失效的菜单目标。SES 忽略应用提供的主题路径。除主题图标名称和应用提供的像素数据外，只接受符合限制、属于当前用户的 `$XDG_RUNTIME_DIR/tray-icon/tray-icon-*.png` 导出文件。

SES 监听 D-Bus 信号，合并短时间内的多次更新，最多跟踪 64 个注册项。按需解析具名图标。DBusMenu 每次只加载一层，每层最多检查 128 个子项，含根层在内最多八层。关闭菜单后释放菜单项及相关订阅。

| 现象 | 检查与恢复 |
|---|---|
| 没有图标 | 用 `ses stats` 检查模式，用 `ses get tray --json` 检查就绪状态。确认可以访问会话总线。若已就绪但数量为零，检查同一总线上是否有 StatusNotifierItem，以及应用是否报告 `Passive` 状态。若应用提供托盘选项，请开启。 |
| 数量大于零却找不到图标 | 对照 `ses stats` 中的 `outputs[].trayVisible` 与 `count`。检查 `bar.right`、输出覆盖设置、折叠列表和控制中心排除项。用 `ses open tray` 查看折叠项。若只看到文字，检查本地图标主题或应用导出的图片。 |
| 菜单为空或突然关闭 | 应用可能没有菜单、变更了菜单布局或失去总线名称。等状态稳定后重新打开。没有文字标签的操作会被隐藏。若发生超时，先确认应用状态，再决定是否重复操作。 |
