# SES 如何处理事件

[English](architecture.md) · [手册首页](../README.zh-CN.md) · [构建](README.zh-CN.md) · [测试](testing.zh-CN.md) · [IPC](../integration/ipc.zh-CN.md)

从一次点击出发，可以沿着这张图找到系统服务和下一帧画面。[App](../../src/wayland/mod.rs) 在主线程管理 Wayland 对象、焦点、桌面界面和渲染。工作线程发回快照并唤醒主循环。窗口、快捷键和显示器布局由合成器管理。

```mermaid
flowchart TD
    CLI["ses CLI"] --> Local["v1.sock / v1.events"]
    Local --> App["App / calloop"]
    Input["Wayland seat and outputs"] --> App
    Feed["Feed / compositor state"] --> App
    Config["Config / reload worker"] --> App
    App --> UI["Shell / Layout"]
    UI -->|Demand and Command| Backend["Backend"]
    Backend --> Native["Native / supervisor"]
    Backend --> Mock["Mock"]
    Native -->|Snapshot and feedback| App
    Mock -->|State| UI
    UI --> Frame["Frame = Scene + targets"]
    Frame -->|Targets| InputMap["Hit testing"]
    InputMap --> App
    Frame -->|Scene| Render["Renderer"]
    Render --> SHM["Wayland SHM"]
    Preview["Offline preview / Mock"] --> UI
    Render --> PNG["PNG preview"]
```

## 主线程何时醒来

[main.rs](../../src/main.rs) 将命令分给客户端、守护进程或离线工具。守护进程加载配置，尽可能监听文件变化，再连接 Wayland，准备[所需接口](../integration/compositors.zh-CN.md)、IPC 和渲染器。每个[显示器](../../src/wayland/handlers.rs)对应一个 `Screen`。顶栏预留高度，鼠标打开的面板按需获取焦点。快捷键和编辑器可以直接请求键盘焦点。桌面点击不会被额外的图层拦截。壁纸、提示文字、通知和屏幕提示各自创建和销毁。

`calloop` 分发 Wayland 输入、套接字、文件变化和工作线程信号。每轮结束时，SES 调整桌面订阅，更新有变化的服务需求，处理到期任务，发布读数并重绘有变化的表面。同步输入法后再等待。可见的时钟按分钟唤醒，播放中的媒体可能需要秒级更新，提示文字、屏幕提示、服务超时和重连也会安排唤醒。帧回调允许提交更新，缓冲区释放事件才允许复用。

[Feed](../../src/wayland/desktop.rs) 实现 [Compositor](../../src/backend/compositor.rs)。自动选择时，niri 首次连接未确认可以转用 [Wayland](../../src/wayland/desktop/protocols.rs)。工作区管理器和各窗口分别在自己的 `Done` 事件提交状态。保留显示器对象，读取时再解析名称，可以处理名称晚到和改名。焦点有歧义时不推断所在屏幕。

## 从面板到系统服务

[Shell](../../src/ui/interaction.rs) 通过 [Backend](../../src/backend/mod.rs) 获取统一的[状态、可用性和操作反馈](../../src/backend/model.rs)。默认的 [Native 实现](../../src/backend/native/mod.rs)按数据源汇总顶栏、面板、订阅、按键、提示和后台需求。音频和麦克风共用一个数据源。`None` 表示断开，`Some(false)` 请求摘要，`Some(true)` 请求详情。最后一个使用者退出后可取消订阅，空闲的工作线程也可退出。交互测试显式选择 [Mock](../../src/backend/mock.rs)。离屏预览也用它，通过同一套界面在没有 Wayland 的情况下生成 PNG。

[调度器](../../src/backend/native/supervisor.rs)让适配器共享单线程 Tokio 运行时。watch 通道保留最新计划，每个数据源的队列容纳八条请求。epoch 区分订阅，修订号对应命令所依据的状态。[总线连接池](../../src/backend/native/bus.rs)监听服务属主。取消适配器时丢弃未处理的命令。

### 切换电源模式的过程

[电池面板](../../src/ui/services.rs)只在启用 `modules.power-profiles` 后请求电源模式。即使没有电池，独立的电源模式面板也能使用这个数据源。[适配器](../../src/backend/native/profiles.rs)先订阅再读取初始快照，写入前核对修订号、当前服务所有者、可选模式及活动模式。仅凭 D-Bus 方法成功返回还无法确认新模式已经生效。

```mermaid
sequenceDiagram
    participant UI as Shell
    participant N as Native
    participant P as Profiles adapter
    participant D as D-Bus owner
    UI->>N: Demand for PowerProfiles
    N->>P: Plan with epoch
    P->>D: Subscribe and read properties
    D-->>P: Advertised modes and active mode
    P-->>N: Ready snapshot with revision
    N-->>UI: Wake loop and apply snapshot
    UI->>N: Command::Profile
    N->>P: Request with revision
    P->>D: Recheck owner and choices
    alt Selection still valid and different
        P->>D: Set ActiveProfile
        P->>D: Read back active profile
        P-->>N: Fresh state and feedback
    else Selection invalidated
        P-->>N: Invalidate selection without writing
    end
    N-->>UI: Refresh visible rows
```

模式消失后，原行号可能已经指向其他选项。刷新快照，清除过期的焦点和手势，让用户重新选择。[独立总线测试](../../scripts/devices/test_profiles.py)覆盖选项被撤回、写入被拒和收到成功回复但实际未改变的情况。

## 从状态到画面

[布局](../../src/layout.rs)按逻辑像素测量每个顶栏区域。第二版配置只在布局包含时钟时给它留空间。绘制和点击使用同一个矩形。空间不足时，先缩短文字、收起百分比或折叠托盘图标，再移走优先级较低的控件。

[Frame](../../src/ui/mod.rs) 包含场景、点击区域和滚动范围。滚动时图形、点击区域和滑轨一起移动。[输入处理](../../src/wayland/input.rs)在悬停时复用已生效的区域，拖动时保留起点目标，点击和滚动时重新核对状态。新帧排队时继续使用旧区域，直到新帧生效，即使两帧像素相同。

[文字渲染](../../src/render/text.rs)从文件或 Fontconfig 选择字体，用 cosmic-text 排版，Swash 生成字形蒙版。省略号保留字素边界。[输入法](../../src/wayland/ime.rs)和绘制共用文字尺寸。私人内容绕过排版缓存。[变化区域](../../src/render/mod.rs)用外接矩形表示，tiny-skia 按顺序重画相交图元。[缓冲区](../../src/wayland/surface.rs)以自身旧内容为重绘基准，发给合成器的变化区域则以上次提交为基准。[渲染测试](../../tests/render.rs)会对照完整重绘结果。

## 配置如何重载

[Config](../../src/config.rs) 读取一个最大 1 MiB 的普通 UTF-8 TOML 文件，应用默认值，拒绝未知键，检查字段组合。资源路径以这个文件为准。`bar_for` 和[显示设置](../../src/config/display.rs)分别合并单屏覆盖。[主题](../../src/config/theme.rs)依次应用预设、调色板和直接指定的颜色，再检查对比度。[导出](../../src/theme.rs)共用这些颜色。

[inotify](../../src/wayland/watch.rs) 跟踪候选文件、改名和配置代际链接。[后台线程](../../src/wayland/reload.rs)准备候选配置。读取中再次变更时，旧结果会被丢弃。无效配置会保留旧状态，给出不拦截输入的提示。无关更新会保留当前面板状态。[壁纸任务](../../src/wayland/wallpaper.rs)按可见路径共享解码结果。显式重载也会刷新资源。

## 连接和资源回收

[Server::bind](../../src/ipc.rs) 为每个显示锁定一个私有目录。[客户端](../../src/ipc/observe.rs)在传输失败时可以重连订阅，不会自动重放按键。诊断信息要避开私人数据。消息格式见 [IPC](../integration/ipc.zh-CN.md)。

| 端点 | 请求 | 生命周期 |
| --- | --- | --- |
| `v1.sock` | Unix 数据报处理 `open`、`toggle`、`close`、`reload`、`stats` 和 `quit`，每个请求最多 2,048 字节。 | `App::control` 处理普通命令，重载请求需等待工作线程。客户端读取超时为 2 秒，重载为 10 秒。 |
| `v1.events` | Unix 流套接字处理 `get`、`subscribe` 和 `key`。每个连接只提交一条以换行符结尾的请求，上限 1,024 字节。 | [Readers](../../src/wayland/observe.rs) 核对对端 UID，最多同时接受 32 个客户端，并断开读取过慢的客户端。每行响应最多 4,096 字节。断开连接后取消该客户端的数据需求。 |

| 资源 | 生命周期或限制 |
| --- | --- |
| [文本和掩膜缓存](../../src/cache.rs) | 整形后的文本行最多 512 条、1 MiB，字形掩膜最多 2,048 个、4 MiB。达到上限时分批淘汰最久未用的约四分之一条目。单项过大时仍可绘制，但不保留。 |
| [启动器图标](../../src/ui/search.rs) | 每个启动器缓存最多 48 项、512 KiB。缓存预算不包括哈希表、字体映射、整形引擎内部开销和其他位置仍在引用的图片。 |
| [壁纸](../../src/wayland/wallpaper.rs) | 每一代解码图像的预算为 64 × 1,024 × 1,024 像素。 |
| 私密表面 | 条件允许时清零自行持有的私密数据。离开私密面板后分离旧缓冲池。不得修改合成器可能还在读取的缓冲区。其他客户端仍可能持有独立副本。 |

系统唤醒后，[logind 或备用 timerfd 机制](../../src/backend/native/resume.rs)触发重新校验。备用机制在时钟发生跳变后比较启动时钟和单调时钟，再重新注册描述符。两种机制都不可用时，无法可靠识别系统唤醒。

授权提示应与当前仍有效的操作绑定。外部认证时，面板会释放键盘焦点。配对不能暗中授予信任，建立链路也无法单独证明服务已经可用。

[启动器](../../src/launcher/exec.rs)将桌面条目解析为参数列表。D-Bus 服务或方法不存在时，可以改用桌面条目中有效的启动命令。明确拒绝或超时不会触发重复启动。在用户服务中运行时，[直接启动、终端启动和桌面动作](../../src/launcher/service.rs)使用独立的临时应用单元。管理器报错后不得再次在本地启动同一程序。脱离服务管理时，SES 将直接子进程放在独立进程组中并负责回收。由 SES 自身持有的辅助进程仍随服务清理。

拔掉显示器后会释放其表面并取消相关交互。`quit` 会关闭事件流、清理输入法状态，最后尝试把待发消息交给 Wayland。释放服务端时移除套接字并解锁。
