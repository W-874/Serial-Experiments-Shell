# Phase 1 验收与画面对照

本文保留第一阶段的版本和结果。后续进展见[M2 与 M3 验收及当前复验命令](phase2/VALIDATION.md)。

在 x86_64 NixOS 上用正式构建、无头 Sway 1.12 和嵌套 niri 26.04 验证。所有输入都发往新建的临时会话。对照基准是 [DESIGN.md v0.2](../DESIGN.md) 和 [SES-04 PDF](../assets/SES-04.pdf)。原稿只给人和几何检查程序读取，SES 渲染器不加载它们。

[构建与运行](../README.md) · [详细操作](USAGE.md) · [测量](PERFORMANCE.md) · [技术限制](ENGINEERING.md)

## 六页对照

先看第 3 页。上方控制中心只保留五个固定操作。隐藏顶栏的蓝牙和亮度后，两项自动到第二个面板的上半部。下方 Wi-Fi 仍由顶栏直达。

| 设计原稿 | SES 离屏输出 |
|---|---|
| ![原稿第 3 页](../assets/04-03.png) | ![SES 第 3 页](screenshots/review/ses-04-03.png) |

| 页面与原始尺寸 | 参考图 | 程序输出 | 逐页检查 |
|---|---|---|---|
| 1 · 2049 × 1152 | [桌面](../assets/04-01.png) | [展开时钟](screenshots/review/ses-04-01.png) | 时钟对齐整屏中点，当前工作区和时钟分别高亮，面板紧贴 Bar。纯黑区域右边缘相差 1 个导出像素 |
| 2 · 1140 × 519 | [信息中心](../assets/04-02.png) | [媒体、通知与日历](screenshots/review/ses-04-02.png) | 两列各 360 逻辑像素。检查曲名与播放控制、通知时间、中文基线和当日色块 |
| 3 · 615 × 956 | [两种布局和 Wi-Fi](../assets/04-03.png) | [控制中心与网络](screenshots/review/ses-04-03.png) | 两个控制中心分别高 72、156。检查收纳顺序、亮度段条、当前网络的勾与右侧状态。Wi-Fi 起点在拼版中低 1 个导出像素 |
| 4 · 615 × 882 | [蓝牙和音量](../assets/04-04.png) | [设备与音频](screenshots/review/ses-04-04.png) | 连接项和耳机电量、输出设备、总音量和各应用段条。总音量 64% 保留数字，30 段按最近整数点亮 19 段 |
| 5 · 615 × 873 | [亮度、电池、会话](../assets/04-05.png) | [三个独立入口](screenshots/review/ses-04-05.png) | 区分电池管理和会话操作，确认选中反色、模式选项和危险操作颜色 |
| 6 · 2049 × 1152 | [网络桌面](../assets/04-06.png) | [网络直达](screenshots/review/ses-04-06.png) | 检查 360 宽的右贴边面板、顶栏入口和 0 间隙，面板及选中槽边界均相同 |

程序按 1366 × 768 逻辑像素布局，再以 1.5 倍渲染并按原版面裁切。手工逐页检查了层级、间距、字号、实际墨迹中心、图标和中英文混排。另用 [review.py](../scripts/review.py) 检查 11 处面板的左上位置、宽高、激活入口横坐标与宽度。[逐项 CSV](screenshots/geometry.csv) 中 66 项差值均不超过 1 个导出像素。第 1 页时钟和第 3 页两个控制中心的激活区各宽 1 个导出像素。该检查只量轮廓，不能证明字体轮廓或内容逐像素相同。

**保留的差别**包括图标、强调色与未提供素材时的显示。原稿没有使用 Nerd Fonts。按项目方补充要求，42 个默认语义图标全部取自系统的 JetBrainsMono Nerd Font，按字形实际墨迹居中。强调色采用规范的 `#7DCFFF`，原稿部分采样为 `#7CCFFF`。桌面区域统一用 `#232F49` 作对照衬底，嵌套 niri 保留自己的桌面背景。未声明本地封面时显示字体中的 `md-album`。原壁纸和封面没有进入程序。

## 各模块实际画面

以下为正式渲染器生成的 PNG。每张图均包含上下文，不使用设计稿替代程序输出。

| 场景 | 常规状态 | 其他状态 |
|---|---|---|
| Bar、工作区、标题和时钟 | [默认](screenshots/panels/bar.png) · [真实 niri 标题](screenshots/wayland/niri-title.png) | [无电池](screenshots/panels/no-battery.png) · [无合成器数据，音量和亮度 100%](screenshots/wayland/sway-max.png) |
| 信息中心 | [播放器、通知、日历](screenshots/panels/hub.png) | [无媒体](screenshots/panels/no-media.png) · [无通知](screenshots/panels/no-notifications.png) · [六行月历](screenshots/panels/six-weeks.png) |
| Wi-Fi | [无线网络](screenshots/panels/network.png) · [键盘选中](screenshots/panels/network-focus.png) | [关闭](screenshots/panels/network-off.png) · [中英混排长 SSID](screenshots/panels/long-ssid.png) |
| 蓝牙 | [设备](screenshots/panels/bluetooth.png) | [关闭](screenshots/panels/bluetooth-off.png) |
| 控制中心 | [只显示固定项](screenshots/panels/control-center.png) | [收纳蓝牙和亮度](screenshots/panels/collected.png) · [宽度溢出](screenshots/variants/overflow.png) |
| 音频 | [输出与应用流](screenshots/panels/audio.png) | [窄屏](screenshots/variants/audio-narrow.png) · [键盘焦点](screenshots/wayland/sway-audio-focus.png) |
| 背光与电量 | [亮度](screenshots/panels/brightness.png) · [电池](screenshots/panels/battery.png) | [控制中心内调节](screenshots/wayland/sway-collected.png) |
| 会话操作 | [电源菜单](screenshots/panels/power.png) | [二次确认](screenshots/panels/power-confirm.png) |
| 附近分享 | [设备列表](screenshots/panels/nearby.png) · [选择设备](screenshots/panels/nearby-select.png) · [固定在 Bar](screenshots/variants/nearby-bar.png) | [超时](screenshots/panels/nearby-timeout.png) · [错帧](screenshots/panels/nearby-invalid.png) · [无图标键盘操作](screenshots/wayland/sway-nearby-labels.png) |

### 缩放与缺字

离屏测试固定逻辑输出，改变生成的像素数。Wayland 实测固定物理输出，改变可容纳的逻辑尺寸。两者都使用线性缩放的几何与按目标尺寸重新栅格化的字形。

| 逻辑布局 | 1× | 1.25× | 2× | 无图标字体 |
|---|---|---|---|---|
| 信息中心 | [1×](screenshots/panels/hub.png) | [1.25×](screenshots/variants/hub-1.25x.png) | [2×](screenshots/variants/hub-2x.png) | [短标签](screenshots/variants/hub-labels.png) |
| Wi-Fi | [1×](screenshots/panels/network.png) | [1.25×](screenshots/variants/network-1.25x.png) | [2×](screenshots/variants/network-2x.png) | [短标签](screenshots/variants/network-labels.png) |
| 附近分享 | [1×](screenshots/panels/nearby.png) | [1.25×](screenshots/variants/nearby-1.25x.png) | [2×](screenshots/variants/nearby-2x.png) | [短标签](screenshots/variants/nearby-labels.png) |

- Sway 同一个 1366 × 768 输出依次切换 [1.25×](screenshots/wayland/sway-150.png)、[2×](screenshots/wayland/sway-240.png) 并恢复到 [1×](screenshots/wayland/sway-120.png)。2× 时输出为 683 × 384 逻辑像素，信息中心改为上下排列。见[键盘翻至月历底部](screenshots/wayland/sway-240-scroll.png)和[完整窄屏布局](screenshots/variants/hub-stacked.png)。切换前刚做过音量和网络测试，状态与固定样本不同。
- 嵌套 niri 保持信息中心打开，依次切到 [1.25×](screenshots/wayland/niri-150.png)、[2×](screenshots/wayland/niri-240.png)，[用 Page Down 查看月历](screenshots/wayland/niri-240-scroll.png)，再恢复到 [1×](screenshots/wayland/niri-120.png)。焦点和居中位置保持正确，恢复后的画面与初始 1× 图逐像素一致。1.25× 时 `grim` 在 winit 上将 614 行逻辑像素截为 767 行物理像素，实际输出仍为 1366 × 768。
- [双屏实测](screenshots/wayland/sway-two-outputs.png)的右侧虚拟输出为 1920 × 1080，1.25 倍缩放。精简配置只影响右屏。拔除有面板的显示器后，面板和键盘焦点释放。随后再向该输出发请求会得到 `output-unavailable`。
- 分数比例下，独立表面的局部坐标取整和合成器的目标区域取整可能与一张大画布的取整不同。此处检查面板边界、接缝与选中区域，未承诺分数比例下的跨合成器逐像素一致。

## 原生协议与回归结果

| 验证 | 结果 |
|---|---|
| 格式、静态检查、release | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo build --release --locked` 通过 |
| Rust 测试 | 39 项通过，0 失败，0 忽略。主库 11、CLI 3、交互 10、模块 3、外部组件用例 1、渲染 6、外部文件 2、组件库 3。使用已核对散列的系统字体，未跳过像素断言 |
| 像素基线 | 23 个全屏场景、6 个高分辨率场景、3 个缺字回退场景，共 32 项逐像素比较。另将 42 张离屏图全部重新生成，包含 6 页对照、23 张场景和 13 张变体，逐文件比较一致。原生会话另存 20 张截图 |
| 可重复构建 | `nix flake check --offline` 在 x86_64-linux 实际构建。纯构建只运行库、交互、模块、公共组件和外部文件测试，共 30 项，其中 2 项字体断言需另在有字体的环境执行。`nix flake check --offline --no-build --all-systems` 通过两个 Linux 目标的求值，aarch64 未编译或运行 |
| Sway 输入 | [时钟](screenshots/wayland/sway-hub.png) → [Wi-Fi](screenshots/wayland/sway-network.png) → 蓝牙，每次只点击一次。重复点击、外部点击与 Esc 均关闭。关闭后底层 foot 终端收到键入的 `ok` |
| niri 输入和数据 | [真实窗口标题](screenshots/wayland/niri-title.png)，实际切换到第 2 个工作区，再回到第 1 个恢复标题。重复验证[信息中心](screenshots/wayland/niri-hub.png)、[网络](screenshots/wayland/niri-network.png)、[键盘选择](screenshots/wayland/niri-keyboard.png)与焦点恢复 |
| 原生画面 | [键盘选中态](screenshots/wayland/sway-keyboard.png)与时钟、Wi-Fi 三个 Sway 1× 全屏画面均与对应离屏 RGB 完全一致。niri 检查同样三张图的面板和 Bar 从 x=600 到右边缘的部分，RGB 均一致。真实工作区和背景不参与 niri 比较 |
| 字体选择 | 用 Nix 安装包和本机默认字体再次通过原生操作、同字体的离屏与原生像素比较和六页几何检查。切回已指定的三份字体后，42 张离屏输出及 20 张原生截图均与仓库内对应文件一致 |
| 生命周期 | 实测 26 → 32 → 26 的保留高度、取消 Bar 后打开面板、热插拔、跨输出关闭、关闭最后一个 niri 消费者后解除订阅，再恢复订阅。模拟 niri 服务中断并发送第二份全量快照。该用例不重启 Wayland 服务器 |
| 配置和 IPC | 测试启动后创建 XDG 配置目录、原子替换文件、非法高度及对比度保留旧配置、隐藏与禁用、重复实例排斥、未知版本和超大请求。保留原始 `example.toml` 的解析回归 |
| 独立使用与替换 | 从[无 Bar 配置](../examples/standalone.toml)启动，确认零表面、零帧、零定时器和无保留区。独立打开音量后从 y=0 展开，关闭后回到零表面。[模块测试](../tests/modules.rs)覆盖所有模块禁用、信息中心 8 种组合和只替换音量提供者 |
| 系统资源 | [文件用例](../tests/resources.rs)验证相对路径、文件缺失、损坏或超限、停用后不读取封面、更新快照后旧动作失效。[原生用例](../scripts/test-wayland.py)替换播放区 PNG 并检查实际像素，同时验证错误字体路径、无效封面、损坏快照不会中断正在使用的面板。临时 PNG 由测试现场生成 |
| 安装包 | [安装检查](../scripts/check-package.py)在新建空目录内清空字体查询环境。缺少字体和离线快照时得到对应错误，指定系统文件路径后两个场景均可渲染。检查默认包只有一个可执行文件，含所有运行时依赖的 16 个 Nix 路径都不带字体和常见图像文件 |
| 设备模拟 | 验证 Wi-Fi 开关、短输入拒绝与返回后清除、配对、滚轮调节、中键静音、亮度、应用流、危险动作二次确认，未执行设备或会话操作 |
| 扩展样本 | [外部消费端测试](../tests/public_components.rs)只使用公开接口。验证样本字节、键盘和点击、等待时防重、取消、超时、错帧、版本和重连。无符号字体仍能用键盘选择和退出 |

### 迭代中修正的问题

- 对齐顶栏区块和激活背景，统一以整屏中点定位时钟。在 1366 × 768 下，时钟中心 x=683，工作区高亮 32 × 26，信息中心左上角 (323, 26)，网络左上角 (1006, 26)。
- 将封面缺失时的占位改成系统字体中的专辑符号，复核媒体按钮的视觉中心与进度条。激活、取消高亮、媒体更新和列表焦点变化在 1、1.25、1.5、2 倍下，局部更新结果与全帧重新渲染一致。
- 修正 58 宽入口将 `100%` 省略为 `10…` 的问题，槽位宽度不变。用无裁切文本作参照，在 1、1.1、1.25、1.5、1.75、2 倍下检查音量、亮度和信号。
- 宽度不足时可用键盘在通知列表和整个面板之间滚动。清空通知、回到上一级、关闭面板和跨屏切换时清理无效状态。

### 为什么同名系统字体也可能出现差分

本机按族名选择 JetBrains Mono 2.304 的 OTF 文件，审定基线使用同版本 TTF。两者的图标字体和中文字体完全相同，六页几何 CSV 相同。把两组 1366 × 768 的离屏 PNG 解码为 RGB，统计任何一个通道不同的像素，信息中心有 3,676 个，Wi-Fi 有 2,303 个，附近分享有 1,823 个。三个场景中单通道最大差值分别为 27、30、27（范围 0–255）。精确回归时请核对文件内容，日常运行可继续使用自己的字体声明。

## 复验命令

下列命令在仓库根目录执行。截图默认写入 `renders/`，不覆盖审定基线。首次从网络获取依赖时省略 `--offline`。

```sh
nix flake check
nix flake check --no-build --all-systems
nix build
nix develop .#test
python3 scripts/check-package.py ./result
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
bash scripts/with-test-fonts.sh cargo test --workspace --locked
cargo build --release --locked
cargo build --locked --example test-seat
bash scripts/with-test-fonts.sh bash scripts/screenshots.sh target/release/ses renders/check
bash scripts/with-test-fonts.sh python3 scripts/test-wayland.py --binary target/release/ses --shots renders/wayland
python3 scripts/review.py --rendered renders/check/review --panels renders/check/panels --native renders/wayland
for dir in review panels variants; do diff -qr "docs/screenshots/$dir" "renders/check/$dir"; done
python3 scripts/protocols.py
```

测试需要可创建 Wayland 本地套接字的 Linux 环境。嵌套 niri 需要可用的 Mesa EGL 配置。只验证无头 Sway 时可在 `test-wayland.py` 后加 `--suite sway`，此时省略 `review.py` 的 `--native`。

[字体检查脚本](../scripts/with-test-fonts.sh)通过系统 `fc-list` 或指定的三项 `SES_*FONT` 文件核对 SHA-256。缺少匹配文件时明确失败，不下载或安装字体。普通 `cargo test` 使用本机环境，未提供固定路径时跳过依赖指定字体的断言，其他渲染测试仍需可用正文。硬件、输入法、读屏器及其他限制见[工程说明](ENGINEERING.md)。
