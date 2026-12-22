# 系统托盘

托盘默认关闭。要显示托盘，在已有配置中启用 `modules.tray`，再把 `"tray"` 加入所需输出的 Bar 列表。下面的示例仅列出右侧的三个入口。

```toml
[modules]
tray = true

[bar]
right = ["tray", "network", "audio"]
```

每个输出根据 Bar 剩余空间独立排列图标。没有项目时不占位。能放下时，每个应用都直接显示在 Bar 上。只有放不下时才出现箭头，“更多应用”里只列出折叠项。要提前限制数量，可以显式设置 `[tray]` 下的 `maxItems`，取值 1 到 64，默认 64，与服务容量一致。只读模式、模拟模式和禁用模块均不会申请托盘服务名。

托盘图标及折叠箭头各占 28 个逻辑像素，旁边的系统状态按钮至少占 35 个逻辑像素。两组之间最多留 8 个逻辑像素，点击这段空白不会触发任一侧的操作。间距只使用剩余空间，屏幕变窄时优先缩小。

下面三张截图来自隔离的 Sway 桌面。左边是同三个模拟应用，右边是蓝牙、Wi-Fi、音量、亮度、电池、控制中心和会话电源。

| 显示状态 | 顶栏右侧 |
| --- | --- |
| 百分比随位数调整宽度 | ![音量为 9%，电量为 66%](../screenshots/native/bar-values.png) |
| 用 [`iconOnly`](../USAGE.md) 隐藏四项读数 | ![纯图标状态按钮与托盘](../screenshots/native/bar-icons.png) |
| 未插电且电量低 | ![音量为 100%，电池为红色的 9%](../screenshots/native/bar-low.png) |

`ses open tray` 优先打开当前输出的折叠列表。没有折叠项时直接展开第一个可用的应用菜单。如果所有应用都没有导出菜单，就向第一个应用请求上下文菜单。可通过 `ses stats` 对照每个输出的 `trayVisible` 与 `services.tray.count`。

## 操作

| 输入 | 效果 |
| --- | --- |
| 左键或右键点图标 | 直接展开该应用的菜单。点同一图标关闭，点另一图标切换 |
| 没有导出菜单时 | 左键激活应用，右键请求应用自行弹出上下文菜单。声明为纯菜单的应用两键均请求上下文菜单 |
| 中键、滚轮 | 分别请求次要操作与垂直滚动 |
| Tab、Enter、方向右键 | 选择、执行或进入子菜单。不可用项和分隔线跳过 |
| Page Up、Page Down | 在 Bar 上可见且导出菜单的应用之间切换 |
| Esc、方向左键 | 返回上一级。直接打开的根菜单会关闭，折叠项的根菜单会返回“更多应用” |

Wayland 不提供全局光标坐标。向应用发送 `Activate`、`SecondaryActivate` 和 `ContextMenu` 时使用坐标 `(0, 0)`，应用自行弹出的菜单位置由应用和合成器决定。

## 与桌面共存

SES 在会话总线上先查找 [KDE Watcher](https://github.com/KDE/kstatusnotifieritem/blob/master/src/org.kde.StatusNotifierWatcher.xml) 和 [freedesktop Watcher](https://specifications.freedesktop.org/status-notifier-item/latest/status-notifier-watcher.html)。已有服务时仅注册显示端。两者均空闲时，SES 用 `DO_NOT_QUEUE` 申请两个兼容名称。SES 不替换已有服务，也不排队等候。所有者退出后重新判断，禁用时主动释放名称。

支持按服务名或对象路径注册。每个应用的读取、点击、菜单和更新信号都绑定到其唯一连接。旧连接迟到的回复不会覆盖同名新应用。多个输出共享一份状态。处于 `Passive` 状态的项目暂时隐藏，`NeedsAttention` 会显示提示标记。

菜单通过 [DBusMenu](https://github.com/gnustep/libs-dbuskit/blob/master/Bundles/DBusMenu/com.canonical.dbusmenu.xml) 按需逐层读取。每次展开先调用 `AboutToShow`，再读取当前层。布局和属性变化会合并刷新。点击普通项后退出菜单，勾选项保留菜单以显示更新。关闭面板会释放菜单订阅。没有定时轮询。

## 图标与资源

- 最多跟踪 64 项，每层检查前 128 个菜单节点，最多展开 8 层。标题和标签使用纯文本，诊断输出只列出状态、数量和导航标记。
- 优先使用应用提供的[网络字节序 ARGB32 位图](https://specifications.freedesktop.org/status-notifier-item/latest/icon-pixmap.html)。每组检查前 16 张，接受边长不超过 256 像素、字节数一致的图片。每项最多保留一张 64 × 64 以内的缩略图。
- 缺少位图时，在后台按名称查找 [XDG 图标主题](https://specifications.freedesktop.org/icon-theme/latest/)。优先读取 GTK 4 / 3 的 `gtk-icon-theme-name`，未设置时从 Adwaita 开始。依次检查继承的主题、hicolor 和无主题图标，支持 `index.theme` 的普通及缩放目录、无索引的常用目录、`~/.icons`、XDG 的 `icons` 与 `pixmaps`。应用与图标共享最多 64 个 XDG 根目录。
- 本地图标文件上限 1 MiB，位图边长上限 2048 像素。PNG 与 SVG 可按名称查找。SVG 在目标尺寸直接栅格化，限制节点数及嵌套深度，不解析外部文件、字体、内嵌图像或压缩 SVG。找不到时显示标题首字符。
- 托盘不采用应用提供的任意目录或绝对路径。仅另行允许 `$XDG_RUNTIME_DIR/tray-icon/tray-icon-*.png`，要求当前用户拥有的普通文件、单一硬链接、无符号链接、组和其他用户不可写，边长最多 512 像素。所有查找都不访问网络。
- 文件名以 `-symbolic` 结尾的单色图标按前景色显示，普通图标保留原色。应用在原路径更新运行时 PNG 并发出 `NewIcon` 或 `NewAttentionIcon` 后会重新读取。
- 托盘同时最多进行一次本地图标查找。平时只为各输出可见的项目查找名称，展开折叠列表时按需补齐。缓存不持有像素的强引用，普通名称查询失败后 15 秒内不重复查找。

## 隔离验证

在仓库根目录执行以下命令。测试自行启动临时会话总线和无头 Sway，不连接已有桌面。截图参数仅用于合成应用。

```sh
nix develop .#test -c cargo test --locked --lib backend::native::tray
nix develop .#test -c cargo test --locked --lib icons::tests
nix develop .#test -c cargo build --locked --bin ses --example test-seat
nix develop .#test -c python3 scripts/phase3/test_tray.py --binary target/debug/ses --shots renders/m3/tray
```

[真实 Fcitx5 的直接下拉菜单](../screenshots/native/client-tray.png)与[仅含隐藏项的折叠列表](../screenshots/native/private-tray-overflow.png)均来自隔离桌面。应用自行显示的窗口能否获得焦点取决于合成器。传统 XEmbed 托盘需要独立的转换服务。
