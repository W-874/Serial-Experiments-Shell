# Serial Experiments Shell

**SES · 设计与工程交接文档 0.2　｜　2026-12-21　｜　视觉基准 04**

克制，现代，清晰，又有设计感。让用户只用自己喜欢的部分。

## 01　从这里开始

SES 是面向 Wayland 的轻量、模块化桌面 Shell。原型来自一台 ThinkPad X230 上的 Waybar。保留它在 1366 × 768 屏幕上的信息密度，让用户从顶栏直接打开日常操作，同时能把任意一部分换成已有的工具。

**给 Codex 的第一项任务**　先读本文和附录六张图，检查现有仓库、开发环境和用户已有改动。首轮只做第 10 节 M0、M1 和第 14 节的离线样例。交付可运行的桌面切片、测试、截图和测量结果。优先在嵌套会话或离线预览中验证。不要改用户的登录会话、系统服务、个人配置或真实网络。没有真实 Wayland 会话就明确记录未验证项。不要用一套网页 UI 代替原生实现。

| 决策状态 | 内容 |
|---|---|
| 已定 | SES 名称、04 视觉、纯黑直角默认主题、图标优先、时钟信息中心、Bar 直达与自动收纳、独立调用、Nix 支持 |
| 建议起点 | Rust、SCTK、软件渲染、单进程共享状态、TOML、Unix socket、先跑通 niri |
| 待验证 | 渲染及文字栈成本、多屏内存、触控与辅助功能、各协议覆盖、性能预算 |
| 尚未决定 | GPLv3NC 具体条款、应用 ID、发布渠道、扩展协议稳定版本、支持的最低硬件 |

[第四版原始 PDF](assets/SES-04.pdf) 是视觉依据。附录是按原页导出的 PNG。照片、前三版和对话里的伪代码只作背景。图中设备、日期、音乐和百分比均为样例。本文中的配置和命令是拟定接口，当前交付物是设计资料。

## 02　视觉契约

**整块青蓝只标出当前选择。** 例如 Wi-Fi 已开启时图标可亮蓝。点击后整个 Bar 模块填蓝，图标和数字反黑。菜单中已连接的网络用亮色图标和勾标出。方向键移动时高亮跟随焦点，勾保留在实际连接项上。退出后恢复原状。这样即使不能分辨颜色，也能辨认连接状态。

| 令牌 | 基准 | 用法 |
|---|---|---|
| background | #000000 | Bar、面板，默认不透明 |
| foreground / secondary | #E5E5E5 / #A2A2A2 | 正文、时间戳和次要状态 |
| accent / onAccent | #7DCFFF / #000000 | 当前工作区、激活入口、键盘选中行、日历当天、分段填充 |
| track / hover | #323232 / #161616 | 空段、必要的细线、悬停背景 |
| disabled / danger | #555555 / #F7768E | 禁用图标、危险操作。禁用原因用可读的正文色 |
| radius | 0 | 所有容器、菜单、焦点框、段条和按钮。图标按语义保留曲线 |

尺寸用逻辑像素。基准 Bar 高 26，工作区色块宽 32 且顶满整行。右侧面板宽 360，左右内边距约 18，设备行高 40–43。Bar 图标 16，面板图标 18–21。数字和正文 12–14，局部标题 16–17。中央面板 720 × 300，左右各 360。音量条基准 30 段，段宽 6、间隙 2、高 10。显示百分比保留原值，绘制段数取最近整数。窄屏减少段数。

- 首选 JetBrains Mono，中文回退 Noto Sans CJK SC 或思源黑体。按字形基线和实际墨迹调整图标位置。长名称按字素簇省略，保留右侧状态，悬停或聚焦能查看全名。
- 不添加胶囊、圆角、渐变底、模糊依赖、层层卡片、装饰编号和中英双标。优先用间距分组。图标按钮提供提示、键盘焦点和可访问名称。
- 保留可换色能力，可另做 Tokyo Night 深蓝预设。用户主题的强调色与前景须一起验证。默认关闭非必要动画，低配设备不依赖 GPU 特效。

## 03　交互与布局

### Bar 是一级导航

左侧按顺序为启动器、工作区、窗口标题。时钟始终相对整块输出居中。右侧为可配置的托盘和状态入口。第 04 版右侧从左到右为蓝牙、无线网络、音量、亮度、电池、控制中心、会话电源。托盘是可选扩展。电池管理与会话电源分开。

| 入口 | 点击后 | 细节 |
|---|---|---|
| 时间 | 信息中心 | 左上 MPRIS 播放器，左下通知，右侧月历 |
| Wi-Fi | 直接打开网络列表 | 刷新、连接状态、信号、加密提示、凭据输入 |
| 蓝牙 | 直接打开设备列表 | 配对、信任、连接、断开、电量与确认 |
| 音量 | 音频面板 | 总音量、输出设备、按应用调节。中键静音，滚轮调音量 |
| 亮度 | 背光与夜间色温 | 区分内屏、外屏以及当前可用能力 |
| 电池 | 电源管理 | 电量、充电状态、支持的性能模式 |
| 控制中心 | 其余操作 | 只补足未显示的功能及用户固定项 |
| 电源 | 会话菜单 | 锁定、睡眠、注销、重启、关机。危险动作二次确认 |

点击已打开的入口、按 Esc 或点击外部收起。点击另一入口直接切换，不吞掉第一次点击。面板与 Bar 接缝为 0，时钟居中，右侧菜单尽量对齐触发位置并限制在工作区内。紧靠屏幕右缘时贴右，不能覆盖相邻显示器。每个座位默认只保持一个主面板，OSD 独立且不抢焦点。面板关闭恢复原焦点。快捷键或独立调用没有触发矩形时优先用指定输出，其次用合成器提供的活动输出，最后用已知输出。

播放器无会话时，通知向上填充。优先显示最近活跃的播放源，封面缺失用本地图形。进度只在面板可见且播放中更新。通知过多时列表独立滚动。没有通知时保留日历。宽度放不下双栏时采用上下排列并限制总高。桌面缩放后先缩短标题，再移除可选数值，再将低优先级项目移入控制中心。禁止左右模块挤偏时钟。

### 自动收纳规则

每个动作有稳定 ID。组件启用、服务可用、是否出现在 Bar、是否允许收纳四件事独立判断。按输出计算，不能让副屏的配置改变主屏。

1. 从注册表筛出已启用、可展示、支持收纳的动作。工作区、标题、时间和控制中心自身不参与。
2. 计算实际可见的 Bar 项。自动收纳开启时，按配置顺序加入未显示项。固定项可重复出现在 Bar 和控制中心，控制中心内部按 ID 去重。
3. 明确排除优先于自动收纳。固定与排除冲突时配置校验报错。禁用功能永远不被固定项重新启用。设备离线与功能不可用分开处理，例如关闭蓝牙仍需提供开启入口。
4. 没有内容时隐藏控制中心按钮。先按无按钮布局测量，发生溢出后预留按钮宽度再算一次，避免反复跳变。用户完全关闭 Bar 时仍可通过 CLI 打开面板。

**验收样例**　附录第 3 页上方只有麦克风、夜间模式、显示、键盘和锁定五个图标。移走 Bar 的蓝牙与亮度后，两项按原有状态出现在这组图标上方。网络仍在 Bar，点击后直接打开列表。用户隐藏蓝牙图标不等于关闭蓝牙服务。

## 04　模块边界

| 模块 | 责任 | 可替代或降级方式 |
|---|---|---|
| core / ui | 事件、布局、主题、文字、图标、焦点、缓存 | 所有面板共享，只创建所需表面 |
| bar / compositor | 每屏布局、工作区与标题同步 | 可整条替换为 Waybar。通用模式省去不支持的项 |
| hub / calendar / media | 中央信息中心、日期、媒体会话 | 任一子项可关闭，基础日历不依赖在线服务 |
| notifications / osd | 通知所有权、操作、历史、勿扰，短时音量与亮度反馈 | 可用 mako。只保留 OSD 时不申请通知总线名 |
| controls / session | 收纳、快捷开关、会话动作 | 可从外部独立调用，锁屏交给已有锁屏器 |
| network / bluetooth | 状态、扫描、连接、配对和凭据请求 | 支持只读状态、外部代理和完整管理三档 |
| audio / display / power | 音频路由、背光、显示器、电量、性能模式 | 各后端独立检测。缺少接口时隐藏无效操作 |
| launcher / tray | 应用索引、搜索、托盘菜单 | 可用 Fuzzel 或 Rofi。托盘不依赖启动器 |
| extras | 剪贴板、壁纸、存储、输入法、认证、日程 | 第一阶段复用外部工具，按需求接入 |

每个 UI 模块声明所需能力。订阅者计数归零后停止非必要监听，取消异步任务，回收临时缓存。用户明确持有的通知服务或认证代理按其自身生命周期运行。关闭 Bar 后使用独立音频面板不应启动通知、网络或合成器专属模块。

## 05　技术路线与验证

建议先用 Rust workspace，核心单进程、外部扩展独立运行、一个 UI 事件循环，多个按需启用的模块。逻辑边界不要求每个组件单独拆 crate。将 Wayland、字体、渲染和设备接口留在适配层。优先在 niri 验证，不把 niri 变成运行时硬依赖。以下链接用于选型，落地时核对版本、许可证和目标平台再锁依赖。

| 层 | 首选验证 | 主要风险或替代方案 |
|---|---|---|
| Wayland | [SCTK](https://docs.rs/smithay-client-toolkit/latest/smithay_client_toolkit/) + wayland-client + calloop | 需要 layer-shell。缺失时明确诊断。原生菜单定位、焦点及外部点击先做原型 |
| 绘制 | [tiny-skia](https://docs.rs/tiny-skia/latest/tiny_skia/) + wl_shm，按损坏区域更新 | 测低端 CPU、像素格式转换与高 DPI 带宽。对照 GTK4 + gtk4-layer-shell 后再定 |
| 文字与图标 | [cosmic-text](https://docs.rs/cosmic-text/) + Symbols Nerd Font，见第 11 节 | 字体回退、输入法预编辑、双向文本、字形缓存和无障碍需单独验证 |
| 合成器 | [niri-ipc](https://docs.rs/niri-ipc/) 事件流，命令另建连接 | 后续按需加 Sway、Hyprland。不要假定工作区及窗口控制有统一接口 |
| 系统总线 | [zbus](https://docs.rs/zbus/) + 类型化代理 | 异步设备任务通过有界消息队列回 UI。避免为每个模块启动独立运行时 |
| 配置 | serde + TOML，Nix 生成同一结构 | 同一份默认值、约束和测试向量，禁止手写两份语义 |
| 测试 | 固定时间、设备快照、字体与缩放，离屏渲染 | 离屏通过仍需真实协议、键盘、热插拔和多屏验证 |

**为什么先试自绘**　界面主体是短列表、段条和图标，目标机器包含 X201、X230。自绘能精确控制几何和缓冲，成本集中在文本输入、可访问性、缩放和弹窗。Quickshell/QML 与 GTK4 是可比较的实现路线。当前没有实测证明哪条路线更轻。如果输入或可访问性原型不能满足要求，先给出对照数据再选择工具包，避免无限扩张自研 UI 框架。

**数据流**　设备事件 → 规范化状态 → 订阅视图 → 变更区域 → 帧回调提交。用户动作走命令接口，后端确认后更新真实状态。扫描和连接必须支持取消、超时、服务重启、过期回复丢弃。滑块拖动可先局部预览，失败后恢复并提示。共享设备状态和图标、字体缓存，每屏独立管理比例、表面、焦点和缓冲。不要为一条 Bar 分配整屏的持续绘制缓冲。

## 06　代码复用清单

### 先读 Dux 的这些文件

[Dux Modular Shell](https://github.com/duxlabs-dev/dux-shell) 是交互和异常路径的参考。下列链接指向可变分支。实施时记录实际阅读的 commit。QML 和 Go 代码不能直接当作 Rust crate 使用。

- [NetworkService.qml](https://github.com/duxlabs-dev/dux-shell/blob/master/quickshell/Services/NetworkService.qml) 对照后端能力发现、状态和命令分离。
- [DMSNetworkService.qml](https://github.com/duxlabs-dev/dux-shell/blob/master/quickshell/Services/DMSNetworkService.qml) 对照密码请求的 token、字段、取消和关闭事件。测试请求在面板关闭后失效的情况。
- [BluetoothService.qml](https://github.com/duxlabs-dev/dux-shell/blob/master/quickshell/Services/BluetoothService.qml) 对照设备增删、配对代理、不同能力下的降级。
- [AudioService.qml](https://github.com/duxlabs-dev/dux-shell/blob/master/quickshell/Services/AudioService.qml) 对照设备路由、端口、默认输出和流管理。[core/go.mod](https://github.com/duxlabs-dev/dux-shell/blob/master/core/go.mod) 用于定位后端依赖。

### 优先复用系统服务和已有库

| 能力 | 候选实现 | 第一条必须跑通的路径 |
|---|---|---|
| 网络 | NetworkManager D-Bus、[nmrs](https://docs.rs/nmrs/)、[SecretAgent](https://networkmanager.dev/docs/api/latest/gdbus-org.freedesktop.NetworkManager.SecretAgent.html) | 已保存网络重连，再做新网络密码、错误重试。企业认证和 VPN 后置 |
| 蓝牙 | BlueZ + [bluer](https://docs.rs/bluer/) | 已配对设备连接，再做 PIN、数字比对、授权和取消。一般操作不打开 Blueman |
| 音频 | PipeWire / WirePlumber，先评估 libpulse-binding 兼容层 | 获取默认设备、静音与音量，再做按应用音量。不要假定兼容层始终存在 |
| 通知、媒体、托盘 | [通知规范](https://specifications.freedesktop.org/notification-spec/latest/)、[MPRIS](https://specifications.freedesktop.org/mpris-spec/latest/)、[system-tray](https://docs.rs/system-tray/) | 外部通知守护进程存在时不抢占。不能读取其历史时隐藏历史区 |
| 电源、背光 | UPower、logind、power-profiles-daemon、brightnessctl | 先检测权限和能力，再开放操作。外屏 DDC、色温和充电阈值单独评估 |
| 启动器 | freedesktop-desktop-entry、nucleo | 尊重桌面文件可见性和启动参数，默认搜索应用，不把输入交给 shell 执行 |
| 外部工具 | mako、Waybar、swaylock、swayidle、swaybg、cliphist、Satty | 保留用户既有工作流。剪贴板历史默认不接管 |

**复用纪律**　先看上游公开接口和测试。复制或改编源码、图标、字体前逐文件核查授权，记录来源 URL、版本、路径、许可证、修改及署名，保留要求的声明。项目方提出 GPLv3NC（排除 Claude），NC 指 No Claude。具体条款与依赖兼容性待确认，暂不生成正式许可证或沿用标准 GPL 标识。原型中的视觉素材不自动成为可再发行资产。

## 07　配置与可组合性

建议运行时读取 XDG_CONFIG_HOME 下的 ses/config.toml，默认回退到 ~/.config/ses/config.toml。用户配置优先于主题预设，主题优先于内置默认值。热重载先完整校验再原子替换，失败继续用旧配置并报告字段。设备音量等运行状态不写回声明式文件。

以下 TOML 为精简 Bar 样例，对应附录第 3 页中间一图。

~~~toml
[theme]
background = "#000000"
accent = "#7dcfff"
font = "JetBrains Mono"
iconFont = "Symbols Nerd Font"
radius = 0

[bar]
height = 26
left = ["launcher", "workspaces", "window-title"]
center = ["clock"]
right = ["network", "audio", "battery", "control-center", "power"]

[controlCenter]
autoCollect = true
pinned = ["microphone", "night-light", "display", "keyboard", "lock"]
exclude = ["clipboard"]

[modules]
bluetooth = true
brightness = true
notifications = true
~~~

收纳区将自动项放在固定快捷图标上方。要恢复完整版，在 network 前加入 bluetooth，在 audio 后加入 brightness。若使用 mako，设置 modules.notifications 为 false。若完全不用内置 Bar，设置 bar.enable 为 false，保留需要独立调用的面板。

**Nix**　先提供 flake 包、devShell、Home Manager 模块。拟用 programs.ses.enable 控制应用安装和用户服务，用 settings 写入上述 TOML。NixOS 模块负责可选系统集成，按项显式开启，不默认改动 NetworkManager、蓝牙、音频、Polkit 或登录管理器。避免会话自启和 systemd user 重复启动。密钥和密码不进 Nix store。

~~~nix
{ ... }: {
  programs.ses = {
    enable = true;
    settings = {
      theme = { background = "#000000"; accent = "#7dcfff";
                font = "JetBrains Mono"; iconFont = "Symbols Nerd Font"; radius = 0; };
      bar = {
        height = 26;
        left = [ "launcher" "workspaces" "window-title" ];
        center = [ "clock" ];
        right = [ "network" "audio" "battery" "control-center" "power" ];
      };
      controlCenter = {
        autoCollect = true;
        pinned = [ "microphone" "night-light" "display" "keyboard" "lock" ];
        exclude = [ "clipboard" ];
      };
      modules = { bluetooth = true; brightness = true; notifications = true; };
    };
  };
}
~~~

优先保证 Nix 生成结果与 TOML 样例语义等价。后续从共享 schema 导出类型化选项、示例和文档。Cargo features 用于移除可选依赖，普通用户先用统一构建搭配运行时开关，避免不必要的缓存分裂。

## 08　CLI、IPC 与敏感操作

~~~sh
ses daemon
ses open network
ses open bluetooth --output eDP-1
ses toggle hub
ses toggle control-center
ses close
ses get battery --json
ses subscribe audio
ses reload
ses check-config
~~~

命令名为拟定契约。Waybar 的 on-click 可调用 ses toggle network。每条命令必须有明确成功、不可用、未启用和参数错误结果。Unix socket 位于 XDG_RUNTIME_DIR 的用户私有目录，按会话区分实例。约定版本化 JSON 消息、请求 ID、超时、订阅初始快照、断线重订阅和慢客户端背压。只开放明确列出的动作，不提供通用命令执行。

认证代理独立开关。密码与 PIN 只在对应请求有效期内使用，不写日志、状态快照、通用 IPC、通知历史或配置。沿用系统权限和密钥存储。真实注销、重启、关机须明确确认，锁屏必须调用可信会话锁。测试使用假后端。不要用普通遮罩冒充安全锁屏。

## 09　性能和质量门槛

以下为早期目标，不是测量结论。单屏静置、常用模块启用时，SES 进程树合计 PSS 暂定不超过 80 MiB，平均 CPU 低于单核 1%。分别列出外部辅助进程成本，排除合成器并注明口径。不要把 RSS、PSS 和显存混加，也不要把别的 Shell 的传闻数字写成基线。

- 记录硬件、内核、合成器、输出数量、分辨率、缩放、构建参数和功能集。release 构建预热 60 秒，空闲采样 5 分钟，至少三轮。用 smaps_rollup 记录 PSS，记录 CPU 时间、唤醒次数、帧提交数及峰值。
- 对比空 Bar、完整 Bar、打开信息中心、关闭后、增加第二屏以及拔屏。记录第二屏增量。反复开关 100 次，检查缓冲、订阅、任务和内存是否持续增长。静态场景不做连续重绘。
- 测试目标为 X230 基准屏、X201 老核显、X280 移动场景和现代 NVIDIA 多屏。X61 是未来探索项，不作为首版硬件承诺。
- 视觉对照覆盖 1×、1.25×、2×，中英文混排、长 SSID、缺字体、无媒体、无电池、网络关闭、服务重启、外接屏中途拔出。检查鼠标和纯键盘路径。

## 10　交给 Codex 的实施顺序

**M0　验证技术风险。** 建立可重复构建环境，固定字体和假数据。验证 layer-shell 锚定与保留区、共享内存绘制、中英文、分数缩放、外部点击和 Esc。输出最小演示、截屏、依赖与限制。评估输入法和无障碍可行性。若有阻断项先记录再调整后端。

**M1　一个可交互的纵向切片。** 实现纯黑 Bar、niri 工作区及标题适配、中央时钟面板、Wi-Fi 与蓝牙菜单、两种收纳布局。设备与媒体使用确定性假数据。提供示例 TOML、最小 Nix 开发环境、离屏测试与启动说明。应用程序不应在假模式下执行真实系统操作。

首轮验收清单：

- 1366 × 768 下时钟中心在 x=683，Bar 高 26。面板紧贴 Bar，选中入口与当前工作区分别保留蓝色高亮。
- 从时钟切换到 Wi-Fi 再切换蓝牙只需各点击一次。Esc 与重复点击可关闭，键盘可达，无焦点残留。
- 改动配置隐藏蓝牙和亮度后，控制中心自动出现这两项。禁用模块后不再出现。无条目时入口可隐藏。
- 无媒体时没有空播放器。断开 niri IPC 不崩溃。没有真实硬件也能用固定样例生成对照截图。
- 提交前运行格式检查、构建与测试。报告已验证项、未验证项、视觉偏差、测量口径与复现命令。不要把假数据路径标成真实功能。

**M2　真实服务。** 先做只读状态和媒体，再做音量、背光、已保存网络和已配对设备。最后接入凭据和蓝牙代理，验证与外部服务的共存。

**M3　独立使用与发布。** 完成 CLI、Home Manager、通知、启动器、托盘和会话管理。再按需扩展其他合成器、存储、输入法和日程。每个模块要有禁用、缺少服务和独立调用测试。

## 11　图标和设置入口

正文继续用 JetBrains Mono。内置图标优先用 [Symbols Nerd Font](https://github.com/ryanoasis/nerd-fonts) 的 Material Design Icons 子集。默认用比例版，允许换 Mono。固定逻辑格，按字形墨迹居中，禁止图标字宽改变点击区域。图标走 cosmic-text，按字体实例、字形、物理尺寸及子像素位置复用遮罩，换色不重新栅格化。字体配置变更后清理旧缓存。

组件请求语义名（如 wifi、share），主题解析到字形。缺字回退到内置线条或短标签，保留可访问名称。工作区色块、段条和焦点框由 tiny-skia 绘制。托盘与应用图标独立解析，限制解码尺寸。比较字体、少量路径和按需 SVG 的依赖、冷启动与 PSS，再决定是否裁剪字体。

**首版没有独立设置窗口。** 高频操作直达，低频入口自动收纳，模块内部使用可返回的二级页。返回恢复焦点和滚动位置。网络详情可查 IP、网关与 DNS，管理已保存连接及自动连接。蓝牙支持配对、移除、电量与音频路由。高级操作按后端能力展示。显示器排列、键盘布局和指针加速度留给合成器。

主题、布局、快捷键与扩展通过第 07 节配置。提供完整默认值、校验与热重载。未来可选 ses-settings 复用同一 schema，按需启动。遇到 Home Manager 管理的只读配置，显示来源及对应选项，避免覆盖生成文件。

## 12　扩展如何接入

**第一个用例**　用户只想在顶栏看到构建进度。脚本输出进度，SES 绘制段条，任务完成后收起。开发者无需创建 Wayland 窗口，也无需编写主题。官方与第三方扩展使用相同的公开组件和动作接口。

| 形态 | 接口与用途 | 生命周期 |
|---|---|---|
| Script | 任意语言，标准输入输出传逐行 JSON，适合温度、天气、构建进度 | 单次、定时或流式 |
| Service | 独立服务，第 08 节的版本化 Unix socket，适合分享、VPN、剪贴板 | 按需或持续监听，允许无界面运行 |
| Native | 编译期 Rust 模块，适合首方高频状态源 | 共享核心事件循环，仅限受信代码 |

首期不加载第三方动态库，不嵌入脚本引擎或 WebView。清单声明稳定 ID、接口主版本、入口、展示位置、激活方式、请求权限。用户或 Nix 显式启用，重复 ID 和不兼容主版本只拒绝对应扩展。通过包管理器或 flake 固定版本，暂不建设插件商店。

### 组件与数据契约草案

宿主负责字体、颜色、间距、焦点、键盘、缩放、动画和可访问名称。扩展提供图标、文本、列表、开关、设备行、进度、按钮、空状态及动作 ID。禁止任意样式、可执行命令和远端标记。以下为可测试的首帧，包内 fixtures/nearby.json 与此同步。

~~~json
{"v":1,"type":"snapshot","id":"nearby","rev":1,"icon":"share","label":"附近分享","items":[{"type":"toggle","label":"可见 10 分钟","value":false,"action":"visibility"},{"type":"device","label":"Xiaomi 15","detail":"Quick Share","action":"select:p1"},{"type":"device","label":"iPhone 13 mini","detail":"LocalSend","action":"select:p2"}]}
~~~

用户选中第一台设备后，宿主回传如下事件。动作只在当前实例、当前版本已展示的动作集合内有效。

~~~json
{"v":1,"type":"action","id":"nearby","rev":1,"requestId":"r1","action":"select:p1"}
~~~

后端用相同 requestId 确认或报错，并以更高 rev 发布新快照。等待中抑制重复提交，超时恢复可操作状态。重连后重新取得全量快照，丢弃旧连接的回复。限制帧长、项目数及更新速率，合并过期状态，动作结果单独排队。错误帧保留最后有效显示并禁用过期动作。

### 放在哪里，何时运行

- Bar、弹窗和控制中心沿用第 03 节。临时状态可申请顶栏位置，结束后恢复原布局。时钟中心接收日程、待办或媒体。通知支持动作，OSD 用于短暂反馈。后续开放启动器搜索和上下文菜单。锁屏默认拒绝扩展，仅允许显式批准的脱敏只读信息。
- always 随核心运行。on-demand 在首次打开时启动，闲置退出。event-driven 依赖已有事件源唤醒。interval 低频执行且不重叠。persistent 持续监听。传输、确认或写盘尚未完成时禁止闲置退出。
- 一个用户会话内每个扩展只建一个后端，多屏分别渲染。拔屏不取消任务，敏感确认仅在一个活动输出显示。关闭最后一个视图后释放无订阅资源。
- 外部进程崩溃只影响自己的视图。退避重启，连续失败后暂停。权限声明用于审查，真正的访问限制需由操作系统沙箱实施。无隔离时明确提示仅运行可信程序。网络、蓝牙、剪贴板、目录写入分别授权，不广播剪贴板、文件路径与凭据。

## 13　附近分享与手机联动

**ses-nearby** 是第一个官方扩展示例。两个后端独立启用，共享设备列表、接收确认和任务进度。目标是无需安装 LocalSend Flutter 或 Packet GTK 客户端即可互通。协议复用尚未验证。

| 路径 | 优先调查 | 落地前的验证 |
|---|---|---|
| LocalSend | [协议](https://github.com/localsend/protocol)、[官方 Rust 核心与 CLI](https://github.com/localsend/localsend)、[wylited](https://github.com/wylited/localsend)、[CrossCopy](https://github.com/CrossCopy/localsend-rs) | 先测能否脱离 Flutter 构建。验证发现、双向传输、拒绝、取消和版本兼容 |
| Quick Share | [Packet](https://github.com/nozwock/packet) 与其引用的 rquickshare | Packet 公共 D-Bus 仅涉及名称与可见性。评估独立协议层及授权。先测蓝牙开启、同一 Wi-Fi、mDNS 可用的 Android 互传，不承诺 Wi-Fi Direct |
| ses-phone | [Dux 官方 Phone Connect](https://github.com/duxlabs-dev/dux-plugins/tree/master/DankKDEConnect) | 借鉴 KDE Connect / Valent 后端选择。独立提供已配对手机电量、查找、通知及媒体控制。可提供发送动作，无需启动附近发现 |

**发送**　默认隐藏，按需扫描。设备行显示名称与协议，协议不可用时说明原因并保留其余后端。先选文件再选设备，或从设备行进入文件选择器。后续支持拖到 Bar、文件管理器右键、发送剪贴板或截图。相同名称不自动合并身份，允许用户手动关联和指定路由。失败后重试由用户决定。

**接收**　可见性可限时 10 分钟，倒计时结束停止新发现，已有传输继续。持续接收需要后台监听。通知列出来源、文件数量、总大小与接受或拒绝，超时拒绝。无通知模块时提供弹窗或外部交互式确认，无法确认时拒绝。锁屏默认拒绝新请求。信任管理依赖协议支持的可验证身份，默认禁止自动接收。

**传输**　进行中临时显示 Bar 进度，点开可取消。完成后可打开接收目录。文件名与设备名按不可信纯文本处理，限制数量和大小，检查剩余空间。接收目录内安全创建临时文件，拒绝路径穿越和符号链接逃逸，不覆盖已有文件，成功后原子落盘。取消、断线、磁盘满需清理并提示。测试双屏单次确认、过期请求、同名文件及恶意路径。

**独立运行**　未来允许 Waybar 或 rofi 调用 sesctl nearby list、sesctl nearby send ./file、sesctl clipboard history 和 sesctl audio output。sesctl 作为第 08 节命令的客户端，共享协议。无 UI 时发送须明确目标，接收仍须满足确认策略。

### 配置增量示例

以下是未来 Home Manager 字段，合并至 programs.ses.settings。包安装和服务激活由模块另行管理。首轮只读取假数据，禁止据此开启监听。

~~~nix
programs.ses.settings.extensions.nearby = {
  enable = true;
  backends = [ "localsend" "quickshare" ];
  visibility = "on-demand";
  autoAccept = false;
  downloadDirectory = "~/Downloads";
};
~~~

宿主只展开开头的 ~/，不调用 shell。默认收纳到控制中心，在 bar.right 加入 nearby 后常驻顶栏。停用时注销入口与订阅。

## 14　交付边界与后续顺序

**M1 补充验收**　用第 12 节快照走同一套列表渲染和键盘路径。模拟选择设备、取消、超时和错帧，验证动作 ID 与焦点恢复。无符号字体仍可用。允许直接在进程内注入样例。首轮不做外部插件宿主、真实分享、手机配对或设置应用。第 10 节优先，扩展样例不阻塞核心切片。

**后续建议**　M2 加入脚本演示与宿主故障测试。M3 验证独立服务、Nix 分发和多屏单实例。先完成一条 LocalSend 实机收发链路，再单独验证 Quick Share。分别测禁用、隐藏、可见、传输和退出后的进程树成本。

| 优先级 | 候选扩展 |
|---|---|
| 首批 | ses-nearby、ses-clipboard 剪贴板历史、ses-capture 截图录屏与标注 |
| 其后 | ses-colorpicker、ses-vpn、ses-monitor、ses-nix 构建进度与代际查询 |
| 按需 | ses-weather、ses-phone。远期评估其他分享协议 |

## 附录　SES 04 原稿


### 1　时钟展开 · 桌面全景

![时钟展开 · 桌面全景](assets/04-01.png)

### 2　播放器、通知与日历

![播放器、通知与日历](assets/04-02.png)

### 3　控制中心的两种布局和 Wi-Fi 直达

![控制中心的两种布局和 Wi-Fi 直达](assets/04-03.png)

### 4　蓝牙与音量

![蓝牙与音量](assets/04-04.png)

### 5　亮度、电池与会话

![亮度、电池与会话](assets/04-05.png)

### 6　网络菜单 · 桌面全景

![网络菜单 · 桌面全景](assets/04-06.png)
