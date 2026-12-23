# 架构与事件流

[English](architecture.md) · [开发指南](README.zh-CN.md) · [CLI 与 IPC](../integration/cli.zh-CN.md) · [性能实测](../performance/README.zh-CN.md)

`ses` 守护进程是一个 Wayland 客户端。合成器负责窗口布局、工作区管理和全局快捷键。SES 创建图层表面、显示状态，并转发用户明确发起的操作。纯时钟顶栏和启用多项后台功能的桌面共用同一套进程与事件循环。哪些服务需要运行，取决于配置和当前有哪些地方需要这些数据。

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

## 启动与退出

1. [main.rs](../../src/main.rs) 区分离线命令、IPC 客户端和守护进程。`ses render` 使用模拟数据生成预览，与守护进程共用界面和 CPU 渲染器，无需连接合成器就能输出 PNG。
2. [wayland::run](../../src/wayland/mod.rs) 选定配置路径，尝试设置文件监听，然后加载配置。连接 Wayland 后绑定合成器接口、`zwlr_layer_shell_v1` 和 `wl_shm`。分数缩放、viewporter 和文本输入协议为可选项。随后绑定 IPC 端点，用 `Native` 或 `Mock` 创建 `Shell`，并准备渲染器。
3. [输出事件处理程序](../../src/wayland/handlers.rs)为每个输出维护一个 `Screen`，按需创建图层表面。顶栏预留自身高度，面板通常会获得键盘焦点，另一个透明输入表面处理面板外的点击。通知、壁纸、悬浮提示和屏幕提示（OSD）各自管理生命周期。
4. 移除输出时，SES 释放其表面并取消关联的交互。收到 `ses quit` 后，事件循环关闭流式客户端、释放输入法状态、尝试向 Wayland 发送剩余请求，随后返回。IPC 服务释放时删除套接字，并解除该显示会话的锁。

## 事件循环

主线程的 `App` 持有 Wayland 对象、输入焦点、界面状态和渲染器。`calloop` 分发 Wayland 事件、本地套接字消息、配置变化及工作线程的唤醒信号。每次分发后，主循环核对桌面订阅，在状态有变化时重新汇总设备需求，处理到期任务，发布订阅数据，并按需绘制。最后同步输入法，等待最近的截止时间或下一个事件。

时钟显示时，下一次更新安排在下一分钟的起点。媒体播放进度可按秒更新。悬浮提示延迟、OSD 到期、服务超时和重连各有自己的期限。Wayland 帧回调允许继续处理排队的更新，此时上一次提交的共享缓冲区仍可能在使用中。

[Feed](../../src/wayland/desktop.rs) 为选定的数据源实现 [Compositor](../../src/backend/compositor.rs) 接口。自动模式下，若 niri 套接字连接尚未确认，SES 可以回退到[通用 Wayland 协议](../../src/wayland/desktop/protocols.rs)。工作区状态等到管理器发出 `Done` 才提交，顶层窗口状态则按各个窗口的 `Done` 提交。适配器保留输出对象，在读取已提交快照时才解析名称。这样既能处理名称迟到或更改，也不会把尚未完成的事务显示出来。焦点归属不明确时，可以不返回焦点输出。

## 配置、主题与重载

[Config::parse](../../src/config.rs) 反序列化 TOML，填充默认值、拒绝未知字段，再检查跨字段约束。`Config::load` 只读取不超过 1 MiB 的普通文件，并相对于配置文件解析本地资源。SES 只选取一个 XDG 配置文件。用户配置无效时，即使存在系统配置也会中止启动。`bar_for` 用指定输出的字段覆盖全局顶栏设置。[显示设置](../../src/config/display.rs)另行处理 OSD 和壁纸的输出覆盖。

[主题解析器](../../src/config/theme.rs)先选预设，再应用 `theme.palette` 的颜色，最后应用旧版 `theme` 下直接填写的颜色键。为兼容旧配置，`ses` 预设会推导未指定的 surface、border、success 和 warning 颜色。通过对比度检查后，界面才会收到解析完成的 `Theme`。[静态导出](../../src/theme.rs)使用同一组颜色角色，模板替换不会执行命令。

[inotify 监听器](../../src/wayland/watch.rs)处理目录变化、编辑器重命名替换和配置符号链接更新。即使监听不可用，也能显式执行 `ses reload`。[重载工作线程](../../src/wayland/reload.rs)在事件线程之外准备候选配置及变化的字体或封面数据。读取期间若又有变化，发布前会再读一次。显式请求要等到配置生效才收到成功响应，失败时报告错误并保留旧配置。只修改调色板会保留已打开的面板。显式重载还会让同路径的壁纸缓存失效。[壁纸解码](../../src/wayland/wallpaper.rs)独立运行，新图就绪前可以继续显示旧图。

## IPC 边界

[Server::bind](../../src/ipc.rs) 在 `XDG_RUNTIME_DIR` 下锁定按显示会话区分的私有目录。两种协议都使用带请求 ID 的 v1 JSON，客户端核对响应中的版本和请求 ID。

| 端点 | 请求 | 生命周期 |
| --- | --- | --- |
| `v1.sock` | Unix 数据报处理 `open`、`toggle`、`close`、`reload`、`stats` 和 `quit`，每个请求最多 2,048 字节。 | `App::control` 处理普通命令，重载请求需等待工作线程。客户端读取超时为 2 秒，重载为 10 秒。 |
| `v1.events` | Unix 流套接字处理 `get`、`subscribe` 和 `key`。每个连接只提交一条以换行符结尾的请求，上限 1,024 字节。 | [Readers](../../src/wayland/observe.rs) 核对对端 UID，最多同时接受 32 个客户端，并断开读取过慢的客户端。每行响应最多 4,096 字节。断开连接后取消该客户端的数据需求。 |

订阅先发送初始快照，随后只在内容改变时发送更新。已建立的订阅因 I/O 错误断开后，[客户端](../../src/ipc/observe.rs)可以按有上限的退避策略重连。硬件按键操作不会自动重放。订阅只应暴露经过筛选的字段，诊断信息中也应排除搜索词、凭据、剪贴板内容和未经处理的服务错误。

## 服务后端与资源归属

[Shell](../../src/ui/interaction.rs) 持有一个 [Backend](../../src/backend/mod.rs)。两种实现都使用 [State、Health 和 Feedback](../../src/backend/model.rs)。一个提供者可以服务多个模块，例如 `audio` 和 `microphone` 共享音频提供者。界面需要区分服务缺失、操作不受支持和命令尚未完成等状态。

- [Mock](../../src/backend/mock.rs) 提供可重复的模拟状态和操作，无需写入真实设备就能测试布局、导航和反馈。Mock 守护进程仍需 Wayland。要验证服务所有权、剪贴板传输和应用激活，应运行隔离的原生后端测试。
- [Native](../../src/backend/native/mod.rs) 按提供者合并顶栏配置项、打开的面板、IPC 读者、硬件按键、OSD 和已启用后台功能的需求。`None` 表示解除订阅，`Some(false)` 请求摘要，`Some(true)` 请求详情。最后一个使用者退出后释放订阅。所有提供者都没有需求时，无需维持共享服务线程。
- [服务调度器](../../src/backend/native/supervisor.rs)在共享的单线程 Tokio 运行时上运行适配器。watch 通道只保留最新计划，每个提供者的命令队列可容纳 8 个请求。发布快照后唤醒事件循环。订阅代次（epoch）区分前后两次订阅，修订号（revision）标识命令依据的状态。[总线连接池](../../src/backend/native/bus.rs)复用连接并监听服务所有者变化。取消适配器时丢弃仍在排队的命令。
- 系统唤醒后，[logind 或备用 timerfd 机制](../../src/backend/native/resume.rs)触发重新校验。备用机制在时钟发生跳变后比较启动时钟和单调时钟，再重新注册描述符。两种机制都不可用时，无法可靠识别系统唤醒。

### 跟踪一次电源模式切换

[电池面板](../../src/ui/services.rs)只在启用 `modules.power-profiles` 后请求电源模式。即使没有电池，独立的电源模式面板也能使用这个提供者。[适配器](../../src/backend/native/profiles.rs)先订阅再读取初始快照，写入前核对修订号、当前服务所有者、可选模式及活动模式。仅凭 D-Bus 方法成功返回还无法确认新模式已经生效。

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

某一行消失后，不能用它原来的行号指向另一个目标。应取消旧焦点或手势，刷新快照，等待用户重新选择。[私有总线测试](../../scripts/devices/test_profiles.py)演示了选项被撤回、写入被拒绝和服务确认接收却未实际切换等情况。

## 布局、输入和渲染

1. [Layout::measure](../../src/layout.rs) 按输出使用逻辑像素计算布局。先为居中时钟留位，再安排启动器、工作区和窗口标题，最后排布右侧项目。空间不足时先缩减托盘格数，再隐藏百分比，最后移除优先级较低的项目。符合条件的隐藏项可进入控制中心。若控制中心按钮本身需要占位，则重新计算布局。
2. [Frame](../../src/ui/mod.rs) 将有序绘制场景 `Scene`、命中区域和滚动范围放在一起。滚动时，图形、命中矩形和滑块轨道同步平移。[输入处理](../../src/wayland/input.rs)复用已接收布局的目标判断悬停。拖动保留捕获目标，点击和滚动重新核对当前状态。更新排队期间，表面继续使用旧目标，直到接收新帧才替换。即使新旧像素一致也要更新目标。
3. [文本渲染](../../src/render/text.rs)通过显式路径或 Fontconfig 解析少量字体。`cosmic-text` 负责单行整形及字体回退，截断并添加省略号时保留完整字素簇。Swash 提供字形掩膜。渲染器与[输入法](../../src/wayland/ime.rs)共享文本度量。私密文本绕过整行缓存，避免搜索词和剪贴板预览留在字符串键中。
4. [Scene::damage](../../src/render/mod.rs) 计算损伤区域的外接矩形，其中可能包含未改变的像素。CPU 渲染器用 `tiny-skia` 按原顺序重绘与该区域相交的图元。[表面缓冲区](../../src/wayland/surface.rs)在缓冲区边界将逻辑坐标转换为实际像素。向合成器报告的变化以上一次提交为准，重绘空闲槽位时则要与该槽位自身可能更旧的内容比较。[渲染测试](../../tests/render.rs)会对照增量绘制与完整绘制的结果。

## 内存与进程边界

| 资源 | 生命周期或限制 |
| --- | --- |
| [文本和掩膜缓存](../../src/cache.rs) | 整形后的文本行最多 512 条、1 MiB，字形掩膜最多 2,048 个、4 MiB。达到上限时分批淘汰最久未用的约四分之一条目。单项过大时仍可绘制，但不保留。 |
| [启动器图标](../../src/ui/search.rs) | 每个启动器缓存最多 48 项、512 KiB。缓存预算不包括哈希表、字体映射、整形引擎内部开销和其他位置仍在引用的图片。 |
| 壁纸与面板外点击 | 每一代解码图像的预算为 64 × 1,024 × 1,024 像素。有 viewporter 时，接收面板外点击的缓冲区只需 1 × 1 像素，否则要覆盖整个逻辑屏幕。 |
| 私密表面 | 条件允许时清零自行持有的私密数据。离开私密面板后分离旧缓冲池。不得修改合成器可能还在读取的缓冲区。其他客户端仍可能持有独立副本。 |

授权提示应与当前仍有效的操作绑定。外部认证时，面板会释放键盘焦点。配对不能暗中授予信任，建立链路也无法单独证明服务已经可用。

[启动器](../../src/launcher/exec.rs)将桌面条目解析为参数列表。D-Bus 激活由应用服务处理。在用户服务中运行时，[直接启动、终端启动和桌面动作](../../src/launcher/service.rs)使用独立的临时应用单元。管理器报错后不得再次在本地启动同一程序。脱离服务管理时，SES 将直接子进程放在独立进程组中并负责回收。由 SES 自身持有的辅助进程仍随服务清理。
