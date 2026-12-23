# 系统托盘

[English](tray.md) · [手册首页](../README.zh-CN.md) · [模块索引](README.zh-CN.md) · [控制中心](panels.zh-CN.md) · [多显示器](display.zh-CN.md)

系统托盘显示正在运行的应用提供的图标和菜单。默认关闭。想把它放在顶栏右侧，开启模块，再把 `"tray"` 加进 `bar.right`。下面的例子会把整个右侧区域替换成系统托盘。

```toml
[modules]
tray = true

[bar]
right = ["tray"]
```

空托盘不占空间。应用发布活跃的 StatusNotifierItem 后，才会出现第一个图标。如果另一条顶栏也有托盘，两边可能同时显示相同的应用。关闭 `modules.tray` 可以让 SES 停止接收托盘项目。只隐藏顶栏时，托盘仍在后台运行。托盘和[通知](notifications.zh-CN.md)可以分别开关。

## 少显示几个图标

这份布局最多显示四个应用图标。在 `DP-1` 上，托盘会收进控制中心。把显示器名称换成 `ses stats` 里的实际名称。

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

`maxItems` 只计算应用图标，可设为 1–64，默认值为 64。以上面的配置为例，屏幕足够宽时，第五个应用会收进**更多应用**箭头里。每格宽 28 个逻辑像素。较窄的屏幕上，SES 可能折叠更多图标、只留箭头，或隐藏整个托盘。只要没有排除，控制中心可以收纳隐藏的托盘。已经显示的托盘即使固定了也不会重复出现。

## 使用图标与菜单

![应用菜单中有更多子菜单、勾选项和不可用的选项](../../assets/screenshots/tray.png)

悬停可以查看标题。下划线表示应用请求关注。状态为 `Passive` 的项目会隐藏。找不到图片时，SES 用标题中第一个非空白字符代替图标。

- 应用提供菜单时，左键或右键点击图标都能打开。再点一次关闭。点击箭头查看折叠的应用。
- 应用没有 DBusMenu 时，左键请求激活应用，带 `ItemIsMenu` 标记时改为请求上下文菜单。右键请求上下文菜单。Wayland 不提供全局指针位置，SES 发送的坐标是 (0, 0)。
- 中键发送 `SecondaryActivate`。滚轮发送垂直方向的 `Scroll`，在折叠列表里也一样。如何响应由应用决定。
- 用上下键或 Tab、Shift+Tab 移动，Home 和 End 跳到首尾。按 Enter 或空格执行选中项，右方向键请求菜单或打开子菜单。没有标签的操作会隐藏，禁用的项目无法执行。
- 打开可见图标的菜单后，Page Up 和 Page Down 可以在有菜单的可见图标间切换。左方向键或 Esc 返回上一级、回到折叠列表或关闭菜单。也可以点击返回标题。

## 用快捷键打开托盘

绑定 `ses toggle tray` 或运行 `ses open tray`。可以加 `--output DP-1` 指定显示器。SES 优先打开折叠的应用列表。如果所有应用都可见，就打开第一个有 DBusMenu 的应用菜单。都没有时，会请求第一个应用显示自己的上下文菜单，因此可能看不到 SES 面板。没有任何项目时，命令返回 `unavailable`。

在 sh、Bash、zsh 或 fish 中运行 `ses get tray --json` 或 `ses subscribe tray --json`。`count` 包含已折叠的项目，不含被动项目。可以与 `ses stats` 中的 `outputs[].trayVisible` 对照。`attention` 和 `icons` 分别统计请求关注和有图片的项目。`menu`、`entries` 和 `canBack` 描述当前菜单。IPC 省略标题和标签，也不能直接执行任意菜单操作。

## 图标或菜单没有出现

可以先看看应用有没有启用托盘选项。SES 支持 KDE 和 freedesktop 的 StatusNotifierItem 接口以及 `com.canonical.dbusmenu`。只提供 XEmbed 图标的应用需要额外的桥接工具。没有应用注册时，托盘可以正常运行但项目数为零。只读模式下托盘服务关闭。

如果看到字母或小点，说明应用已经注册，SES 没能加载图标。可以对比 `ses get tray --json` 里的 `count` 和 `icons`。SES 可以按名称查找主题图标，也接受最大 256 × 256 的位图。应用只发来一张 512 × 512 的位图时，就会显示文字。应用直接提供 PNG 路径时，SES 只接受 `$XDG_RUNTIME_DIR/tray-icon/tray-icon-*.png` 下符合限制、归当前用户所有的文件。放在应用缓存目录的图片和应用指定的主题目录都会被忽略。

菜单由应用提供。应用修改布局或失去总线名称时，菜单可能消失。重新打开可以看到最新的选项。已经发送的命令仍可能生效。

### 共用会话总线

SES 需要访问[本机会话总线](../integration/environment.zh-CN.md)，并有权注册托盘宿主、联系应用。它在 `/StatusNotifierWatcher` 上先找 `org.kde.StatusNotifierWatcher`，再找 `org.freedesktop.StatusNotifierWatcher`，向第一个已有的监听服务注册。两者都没有时，SES 尝试提供这两个名称，已有的占用者不会被替换。停用模块时会释放这些名称，应用可能需要重新注册。

SES 最多跟踪 64 个注册项，合并处理信号，按需查找具名图标。菜单按所属应用逐层加载，每层最多 128 个子项，含根节点最多八层。关闭后释放菜单行和相关订阅。
