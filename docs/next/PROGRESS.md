# SES 开发与复验记录

分支 `codex/ses-reliability-compositor-themes` 从 `935baf8` 开始。设计依据为 [DESIGN.md](../../DESIGN.md)。[交付报告](DELIVERY.md)汇总当前能力与实机边界，[复审核对表](REVIEW.md)区分上轮问题和本轮待核实项。

## 2026-12-22 日用修复

上次报告 `d4d65d6` 之后的 10 个提交可按四个主题追踪。下表的提交按主题分组，精确顺序见 `git log --reverse --oneline d4d65d6..3a08833`。

| 提交 | 可以复现的变化 |
| --- | --- |
| `87a4078`、`474c6a7`、`74ae962`、`557ab4e`、`9cd3732`、`ed63ce5` | 配对时可能短暂出现链路，但服务尚未可用。现分别核实配对、链路和服务发现，保留连接失败后的重试。[日用配置](../../examples/daily.toml)启用按次授权。隔离用例等待扫描取消及新一帧悬停反馈后点击，覆盖授权中止、对端变化、迟到事件及重试 |
| `8052b2b` | [通知](../phase3/NOTIFICATIONS.md#优先级配色)按优先级映射到主题颜色，检查同文案的弹窗、替换、过期记录与详情。勿扰继续生效 |
| `ebfa0d2`、`126e0f9` | [启动器](../phase3/LAUNCHER.md)使用合成器绑定。等待启动时取消额外状态行，测试同一选择只提交一次，等待期间列表位置和像素不变 |
| `3a08833` | 统一 Wi-Fi、音量、亮度、电池的读数与宽度。没有读数、配置隐藏或窄屏省略百分比时保留 35 像素按钮。托盘间距只用剩余空间。新增[按输出配置](../phase3/NIX.md)与[三种实际画面](../phase3/TRAY.md) |

## 复验本版

从仓库根目录执行。第一条命令核对受测版本与当前提交的非 Markdown 文件。构建与测试需要 Nix 依赖，固定像素对照还需要[校验脚本](../../scripts/with-test-fonts.sh)指定的三份字体，可通过 `SES_FONT`、`SES_CJK_FONT` 和 `SES_ICON_FONT` 指定路径。背光隔离测试使用 bubblewrap 和非特权用户命名空间。以下操作不切换系统配置。

```sh
git diff --exit-code 3a08833 HEAD -- . ':(exclude)*.md'
nix develop .#test
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo build --locked --bin ses --examples
bash scripts/with-test-fonts.sh cargo test --locked --workspace
cargo test --locked --lib backend::native::audio::tests::private_pulse_server -- --exact --ignored
cargo build --locked --release --bin ses
```

在同一个开发环境运行以下命令。将 `bin` 换为 `nix build` 生成的 `result/bin/ses` 可复验打包版。测试会创建临时桌面与私有总线。检查单条路径时可直接调用对应脚本，例如 `bash scripts/with-test-fonts.sh python3 scripts/phase2/test_bluetooth_pairing.py --binary "$bin"`。

```sh
bin=target/release/ses
dst=$(mktemp -d)
bash scripts/with-test-fonts.sh bash scripts/test-native.sh "$bin" "$dst/private"
bash scripts/with-test-fonts.sh bash scripts/screenshots.sh "$bin" "$dst/offline"
bash scripts/with-test-fonts.sh python3 scripts/test-wayland.py --binary "$bin" --shots "$dst/wayland"
python3 scripts/protocols.py --binary "$bin" > "$dst/protocols.json"
cmp docs/protocols.json "$dst/protocols.json"
python3 scripts/review.py --rendered "$dst/offline/review" --panels "$dst/offline/panels" \
  --native "$dst/wayland" --goldens docs/screenshots > "$dst/geometry.csv"
cmp docs/screenshots/geometry.csv "$dst/geometry.csv"
```

### 如何判读结果

- 工作区 175 项通过。默认忽略的私有 Pulse 和[只读图标检查](../phase3/LAUNCHER.md)另行通过。Nix 构建只选择部分测试，包内的 160 项与工作区有重叠。详见 [Nix 检查](../phase3/NIX.md#离线检查)和[六个主题解析器](../../scripts/test-theme-apps.py)。
- 私有集成从 27 组增加到 28 组。新增的[蓝牙配对用例](../../scripts/phase2/test_bluetooth_pairing.py)同时跑私有 BlueZ 和嵌套 niri 指针路径。[资源检查](../../scripts/phase2/test_lifecycle.py)完成 100 次开关，线程、观察者、文件描述符和顶栏缓冲恢复。没有采集长时间性能数据。
- 65 张基线包含 42 张离屏图与 23 张 Wayland 图。相对上次报告，更新了 [Wi-Fi 关闭](../screenshots/panels/network-off.png)、[niri 标题](../screenshots/wayland/niri-title.png)、[满值滑块](../screenshots/wayland/sway-max.png)三张图，变化均限于顶栏右侧。标题场景隐藏宿主亮度读数。新增[纯图标](../screenshots/wayland/sway-icon-only.png)场景。原始设计图、几何表和协议快照不变。
- [十套主题图](GALLERY.md)及[托盘分组示例](../phase3/TRAY.md)单独核对，不计入上述 65 张。NixOS 与 Home Manager 对同一输入生成相同 TOML。用打包版加载全局 `iconOnly` 列表，所得画面与纯图标基线逐字节一致。

## M3.5 至 M5 历史记录

以下内容记录截至 `d4d65d6` 的原始交接。前序参考 [M2/M3 交接](../phase2/PROGRESS.md)、[验收](../phase2/VALIDATION.md)及[未验证范围](../phase2/KNOWN_ISSUES.md)。

### 范围与顺序

1. M3.5 已集成。将设备快照和能力作为唯一 UI 契约，保留独立的模拟执行器。补齐真实 Wi-Fi 断开，统一模块门控及快捷键、查询、面板行为。核对配置重载、总线、托盘、剪贴板与渲染生命周期。使用合成设备、私有总线、私有 Wayland 与固定字体测试。
2. M4 已集成。让事件循环只消费合成器适配器。区分自动、通用、niri 和模拟。集中模块元数据，梳理代码、测试和文档入口。
3. M5 已完成并通过集成验证。先核查 DMS 源码与许可，再实现静态配色、导出和 Nix 组合。核对日用需求、做全局复审、独立恢复 Git bundle。

### 起点核实

- [State](../../src/backend/mod.rs) 原先以可选 System 区分后端。电池、通知、播放器各有重复副本。菜单中模拟设备在 [menus](../../src/ui/menus.rs)，真实设备在 [services](../../src/ui/services.rs)。仅模拟路径执行 Disconnect。
- 原先通知默认配置和实际名称申请条件不同，功耗模式嵌套显示和独立调用也有不同默认值。保留通知服务显式启用的安全边界。
- 主循环直接存储 niri，封面在配置存在时触发重建。服务设置整体比较、剪贴板退出与托盘总线过滤分别在私有会话复现和验证。
- 现有设备与协议覆盖不等于已验证真实硬件写入。使用隔离测试，不读登录桌面的剪贴板，不申请其独占服务，不更改用户配置。长期性能与对照测试继续暂停。

### 各阶段验证范围

各阶段按实测记录结果，未跑项目单列。开发环境使用 `nix develop .#test`，项目命令见[原验收入口](../phase2/VALIDATION.md)。编译缓存、日志、工作树和候选图片放在 Git 忽略目录。以 `git status -sb` 及 `git log --oneline 935baf8..HEAD` 确认最新进度。

### M3.5 网络

主动断开使用 NetworkManager 的 [DeactivateConnection](https://networkmanager.dev/docs/api/latest/gdbus-org.freedesktop.NetworkManager.html) 指定单个已激活的 Wi-Fi 连接。进入确认页、确认提交与服务执行前均核对目标。重新读取对象后验证唯一所有者、设备、接入点、活动路径、配置与 UUID。不会调用影响整块网卡自动连接策略的 [Device.Disconnect](https://networkmanager.dev/docs/api/latest/gdbus-org.freedesktop.NetworkManager.Device.html)。网络管理器仍可按既有策略重新连接。身份不完整或配置有歧义时不提供误导性的操作。操作收到回复和实际断开事件才报告成功。

通过 8 项网络单元用例、8 项服务 UI 合约用例和私有 `disconnect`、`network_details`、`radios`。原歧义用例曾预期后端在提交后报过期，现同时断言无连接按钮、伪造动作被拒、无请求且操作状态不变。另保留已提交操作遇到旧身份时的拒绝检查。

### M3.5 状态和面板

- [领域模型](../../src/backend/model.rs) 直接持有按提供者拆分的快照。移除可选 System、重复的通知和电池副本以及从 System 向旧 State 的同步。模拟和真实设备都经 [services](../../src/ui/services.rs)、[hub](../../src/ui/hub.rs)、同一命令确认与脱敏查询路径。模拟凭据仅计算字符数，模拟器不能调用宿主设备。
- [面板对照测试](../../tests/services.rs) 将相同观测分别送入模拟和录制适配器，比较场景、文字、控件范围和动作。另覆盖发现中、断线、权限不足、错误、不支持。旧交互测试已改走设备详情、确认、取消、失效表单、密码长度验证与显式断开。
- 通知与功耗模式均显式启用。演示场景显式展示通知和电源模式，尊重用户的禁用值。默认守护进程及模拟守护进程不会自行开启这两项。音频有多个输入时显示路由选项，单输入仍有独立麦克风面板。电池行打开详情，模式保留在一级。已保存和已配对状态在设备详情显示。
- 首轮对比发现直接采用原生菜单会改变音频和电池几何。按 DESIGN.md 恢复一级尺寸，保留详细状态与控制。固定字体的离屏逐像素测试已通过，未替换原 PNG。阶段快照补跑了完整 Wayland 验证与集成检查。

### M3.5 资源与隐私

- [提供者生命周期](SERVICES.md) 按配置投影，按需连接两条总线。无 logind 时保留非周期恢复事件。保护托盘归属，处理无关信号与目标事件溢出。独立工作树通过私有总线、Pulse 与协议用例。
- [剪贴板](../phase3/CLIPBOARD.md) 增加断线恢复、清零和短数字策略。私有场景不保留文本缓存，最后一份缩略图引用释放时清零，合成器未释放的缓冲不能覆写。私有数据控制测试覆盖敏感 MIME 不请求内容。
- [热重载](../../src/wayland/reload.rs) 单个短时工作线程验证配置、封面和变更的字体。合并过期请求，成功发布后才应答。固定字体私有 Sway 验证了阻塞的 fc-match 不影响面板、键盘和 IPC，重复重载、封面替换和单独颜色变化均没有重建字体。单独配色保留面板。
- 集成的调试构建已通过。原工作区的文档测试恰逢另一改动的合并冲突。随后改用固定提交的独立工作树完成复测，避免并行改动影响结果。

### M4 适配和结构

[合成器矩阵](COMPOSITOR.md) 和 [接入流程](MODULES.md) 已更新。实测 Sway 和嵌套 niri 均提供 ext-workspace-v1 和 wlroots foreign-toplevel v3。新增私有测试通过跨屏、标题移除、工作区激活、模式切换和忽略诱饵 IPC 检查。原路径继续验证自动探测和断线退避。模块元数据集中声明，写入确认靠近设备面板。根配置和 compact 的字体不同，保留兼容样例与原测试。

M3.5 固定快照 2523c55 完整 workspace 测试 153 项通过、2 项按原约定忽略，文档测试通过。其中私有 Pulse 已单独执行通过。Clippy 的冗余匹配问题在 495b1cc 修复，M4 再检通过。Nix 构建、flake check 和两种模块生成均通过，正式包 26 组私有用例中有 25 组首轮通过。媒体单独复测通过，首轮现象和后续修复见下。

M4 快照 449eccc 的工作区测试通过 154 项，保留 2 项常规忽略。Clippy 全目标无警告，格式差异已在 0f68e41 处理。保留既有默认配色截图与兼容配置。Nix 构建、flake check、两种模块生成以及正式包的 27 组隔离用例通过。M3.5 和 M4 均验证了实际 Home Manager 生成配置在双屏 Sway 和嵌套 niri 的行为。

### M5 主题、日用与交接

- 先查阅 [DMS 2.1.2 上游和本机实现](DMS-THEMES.md)，再实现[十套静态预设、语义色和离线导出](THEMES.md)。[预览图](GALLERY.md)由同一 SES 离屏场景生成。抽查默认、Latte、Moon 的中文、顶栏和日期。首轮对 Kitty 只核对文本。后续在独立的 theme-test 环境补齐六个解析器的全部 60 种组合，均通过。
- [日用功能对照](DAILY.md)包含 X280 的工作流、职责边界和三种 Nix 用法。[评审核对表](REVIEW.md)列出全部 17 项和保留的取舍。NixOS 和现有 Home Manager 源码的模块求值均通过。
- 先后对 90e9d0f 和 6e455f0 创建完整分支 bundle，在空目录验证克隆、提交与校验和。交接包中的 RESTORE.md 与 COMMITS.txt 指明最终归档的提交。
- 曾因供电不足暂停重编译，恢复外接供电后继续。验证使用隔离桌面，未执行真实设备写入、会话电源操作或长测。

### 合并后的独立复查

- 复查模块状态、CLI、服务门控和跨输出映射，发现模拟数据即使关闭模块也可能在 stats 中显示就绪。统一 IPC 订阅主题名称，按可用消费者屏蔽关闭的模拟来源。新增麦克风与会话锁共用提供者的回归。
- 用合成错误值复现 TOML 错误原文出现在命令行的情况。改为位置、简单字段名和固定提示，统一配置读取上限 1 MiB。为离线校验和运行中拒绝重载加断言。
- niri 在没有标题消费者时丢弃窗口标签，重新启用时要求新快照。通用和 niri 标签复用设备文本的单行过滤。处理失去响应的 fc-match，并为超时后继续重载补用例。收紧私有搜索、截断文本的释放与缓存测试。
- 已复核主题导出构建输入，模板和配置都在 Nix 依赖图内。复核链接时发现硬件键锚点缺失，已补对照表并检查相对路径与 Markdown 标题。
- 按使用者随后明确的要求结束前次临时试用。原 niri 配置校验通过且文件摘要未变，DMS 恢复运行，顶栏、背景、通知名和托盘名已核对。此后的验证继续使用隔离环境。

### 回归定位和复验

- 旧的 Wayland 用例在空配置下预期两条模拟通知，与显式启用规则冲突，造成五张截图差异。先断言空配置禁用通知，再为预览显式开启该模块。原基线保留。M3.5、M4 阶段二进制均用修正后的夹具核对，64 张图逐字节一致，几何表和协议快照一致。
- 无响应的 niri 端点曾让自动模式卡在等待握手。补充私有套接字复现，初次连接被拒或握手超时转用通用协议。已经确认的 niri 和显式指定的适配器仍按退避策略重连。
- M3.5 正式包首次运行 mpv 时已播放但无法定位，原日志不足以确定当时具体缺失的字段。用隔离夹具复现一种会造成相同症状的时序，首次获取元数据早于时长就绪，播放器没有再次发信号。原版本无法恢复，ec6ac17 对不完整的可定位曲目补读一次。私有总线验证补读次数、直播流停止查询以及真实 mpv 控制与重启。
- 切色测试扩展到全部十种预设，逐一比较顶栏、选中区和面板的实际像素与导出颜色。检查面板坐标、封面和字体重载次数不变，错误配置回退仍保持最后一个非默认主题。
- 集成版本完整工作区 166 项通过。另两项默认忽略的私有 Pulse 与本机图标检查单独执行通过，43 个应用条目的图标均可解析。两种 Linux 架构的 flake 求值通过。只在 x86_64-linux 上实际构建。

### M5 初次交接检查

- 运行时代码为 ec6ac17，含 Nix 示例验证的提交为 6e455f0。初次 M5 构建收到终止信号。相同包的重试成功。三个阶段均通过 Nix 构建、flake check、NixOS 与 Home Manager 26.11 的模块检查。正式包和调试版均通过 27 组私有测试。100 次面板开关后线程、观察者、文件描述符和顶栏缓冲恢复。
- 确认实际 Home Manager 生成配置与最小接口测试生成结果一致。时钟与独立面板在私有 XDG 链接切换时按需启停。原版与带 Mocha 的日用配置各自在双屏 Sway 和嵌套 niri 通过。六个应用解析器通过 60 项组合。正式包无捆绑字体或图片。
- 正式包固定字体复验 64 张原基线与 10 张新增主题图均逐字节一致，几何表和协议快照一致。私有 Fcitx5/Rime、foot、notify-send、托盘菜单和真实 mpv 通过。未运行长测。真实设备写入、登录和休眠验证保留到 M6，集中性能分析保留到 M7。
- 初次交接时已清理临时工作树及调试程序副本，保留历史资料、测试结果和脚本。当时的本地交接包只含分支完整历史和恢复所需文件，后续日用修复见文首。
