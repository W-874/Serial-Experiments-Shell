# 原生系统集成与日用桌面验收

在 [X280](X280.md) 的 x86_64-linux 环境验证。运行代码截至 `3f507c9`，包含 `939a64e` 的托盘调整和 `fefcf96` 的电源与居中修正。实际试用只切换当前会话，未改写 niri 原配置和登录启动项。范围边界见[待验证项](KNOWN_ISSUES.md)，启动方式见[使用手册](../USAGE.md)。

## 与第一阶段对照

| 项目 | 第一阶段交接版 `f44dc07` | 当前版本 |
|---|---|---|
| 设备、播放器 | 固定样本 | 默认原生服务，另有强制只读和独立 Mock |
| 信息中心 | 模拟 Duvet / bôa、通知、日历 | MPRIS、可选通知服务和时钟日历按需组合。可单独打开子面板 |
| 无线设备 | 内存模拟 | NetworkManager 与 BlueZ 的状态、操作、失败恢复和可选凭据代理 |
| 独立运行 | 可隐藏顶栏，支持部分面板 | 独立面板、查询、订阅、硬件键、通知、托盘、壁纸、剪贴板和会话管理 |
| 中文 | 字形显示、键盘导航 | 搜索框可直接使用输入法。真实 Fcitx5 与 Rime 通过 |
| 配置 | TOML 和 Nix 包 | 同一份 TOML，NixOS 与 Home Manager 模块，支持配置链接热更新 |
| 设备信息显示 | [原版 niri 顶栏](../screenshots/phase1/niri-title.png) | [当前 niri 顶栏](../screenshots/wayland/niri-title.png)。两图均来自临时桌面，没有连接设备服务时不显示模拟数值 |
| 资源结果 | [原主机单轮](../PERFORMANCE.md)与 [X280 历史记录](PERFORMANCE.md) | 只检查资源释放，正式采样暂停 |

## 实际运行截图

屏幕来自一次性 Wayland 会话。没有截取登录桌面。每组标出了内容来源。所有设备写入、虚拟键盘与指针操作只发送到私有环境。

| 数据来源 | 画面与观察 |
|---|---|
| X280 实体设备，只读 | [已充满与电池健康度](../screenshots/native/x280-battery-120.png)、[拔电后顶栏](../screenshots/native/x280-bar-unplugged.png)、[低电量接电](../screenshots/native/x280-bar-plugged.png)、[实际背光](../screenshots/native/x280-brightness-120.png)。使用系统总线、内核和本机 Pulse 端口，未改变设置 |
| 真实播放器 | [mpv 播放](../screenshots/native/mpv-playing.png)。私有 MPRIS 会话和程序生成的测试音频，输出为空设备 |
| 真实输入法 | [拼音候选](../screenshots/native/fcitx-candidates.png)、[提交后中文匹配](../screenshots/native/fcitx-commit.png)。候选窗来自 Fcitx5，应用名是合成的 |
| 真实桌面应用 | [foot 与 notify-send](../screenshots/native/client-notification.png)、[Fcitx5 键盘图标](../screenshots/native/client-tray-icon.png)、[直接下拉菜单](../screenshots/native/client-tray.png)。测试通知按钮返回 `open`，终端保留焦点 |
| Home Manager 生成的日用配置，嵌套 niri，合成服务与内容 | [启动器、提示和通知](../screenshots/native/daily-desktop.png)、[信息中心](../screenshots/native/daily-hub.png)、[控制中心](../screenshots/native/daily-controls.png)、[托盘菜单](../screenshots/native/daily-tray.png) |
| 私有设备与协议对端 | [虚拟音频流](../screenshots/native/private-audio-stream.png)、[网络列表](../screenshots/native/fixture-network.png)、[蓝牙信任确认](../screenshots/native/fixture-bluetooth-trust.png)、[功耗模式](../screenshots/native/profiles-standalone.png)、[本地测试封面](../screenshots/native/fixture-local-art.png) |
| 嵌套 niri 和合成窗口 | [2 像素直角边框和 4 像素间距](../screenshots/native/niri-borders.png)。私有 Sway 另验证[折叠列表仅保留隐藏项](../screenshots/native/private-tray-overflow.png) |
| 合成内容和临时 logind | [剪贴板历史](../screenshots/native/private-clipboard-history.png)、[通知操作](../screenshots/native/private-notification-actions.png)、[会话确认](../screenshots/native/confirm.png)。没有向本机会话发送管理操作 |

## 复验准备

在仓库根目录运行。需要系统中已有与[参考摘要](../../scripts/with-test-fonts.sh)一致的三份字体。可用 `SES_FONT`、`SES_ICON_FONT`、`SES_CJK_FONT` 指定现有文件路径。字体仅用于开发和画面对照。精确像素回归缺少字体时会明确失败。私有背光测试还要求允许非特权用户命名空间和 bubblewrap。

```sh
nix develop .#test
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --locked --bin ses --examples
bash scripts/with-test-fonts.sh cargo test --locked --workspace
cargo test --locked --lib backend::native::audio::tests::private_pulse_server -- --exact --ignored --nocapture
cargo build --locked --release --bin ses
```

标准工作区测试 140 项通过。私有 Pulse 测试单独通过，另有一项[只读的本机图标覆盖检查](../phase3/LAUNCHER.md)，本次解析到全部 40 个应用的图标。合计 142 个不同用例，覆盖状态模型、失效目标、顺序、边界值、组件、配置、CLI 和离屏回归。

## 图层与像素

```sh
bin=target/release/ses
mkdir -p renders/verify
bash scripts/with-test-fonts.sh bash scripts/screenshots.sh "$bin" renders/verify/offline
python3 scripts/protocols.py --binary "$bin" > renders/verify/protocols.json
cmp docs/protocols.json renders/verify/protocols.json
bash scripts/with-test-fonts.sh python3 scripts/test-wayland.py --binary "$bin" --shots renders/verify/wayland
python3 scripts/review.py --rendered renders/verify/offline/review \
  --panels renders/verify/offline/panels --native renders/verify/wayland \
  --goldens docs/screenshots > renders/verify/geometry.csv
cmp docs/screenshots/geometry.csv renders/verify/geometry.csv
```

- 6 页、23 个面板及 13 个变体共 42 张离屏 PNG。与设计原稿的 11 组矩形及选中区域逐项比较，最大偏差为 1 个导出像素。[几何表](../screenshots/geometry.csv)与[协议记录](../protocols.json)未变。
- 按新要求将顶栏图标和百分比作为一组居中。检查旧基线的差异只落在顶栏预期区域，再更新图像。原有的 niri 工作区特例已移除，Mock 固定选中工作区 1。标题用例在不提供设备服务时显示真实的缺失状态。旧画面仍可从[第一阶段存档](../screenshots/phase1/niri-title.png)和 `eacb186` 查看。
- 42 张离屏图与 22 张 Wayland 截图均逐字节复现。检查覆盖全图，不再跳过工作区和右侧状态栏。额外按 1、9、10、55、99 和 100 的数值组合检查四档缩放下的实际着色边界。
- Sway 和嵌套 niri 走通 1×、1.25×、1.5×、2×、窄屏滚动、工作区切换、同一座席重新启动、键盘映射晚到、跨屏关闭、拔出和焦点归还。配置测试覆盖普通写入、原子替换、创建和切换符号链接、损坏目标、命名管道与目录移走重建。连续更换目录保留旧文件，每次核实仅监听新目录。

## 服务、输入与释放

```sh
bash scripts/with-test-fonts.sh bash scripts/test-native.sh target/release/ses renders/verify/private
niri validate -c docs/phase3/bindings.kdl
niri validate -c docs/phase3/niri.kdl
```

Cargo 发布版和 Nix 正式包各自通过全部 23 组检查。首轮复验发现第一个应用的菜单请求与下一帧提交之间可能丢失第二次点击。`3f507c9` 将图标列表的身份变更和菜单行刷新分开处理。用例在第一次请求到达时直接点击另一个图标，再返回上一份菜单，核实第二个应用已收到请求且菜单未被覆盖。[统一入口](../../scripts/test-native.sh)只使用临时环境。用例可按 `scripts/phase2/test_<名称>.py` 或 `scripts/phase3/test_<名称>.py` 单独运行。第二个日用用例为 `test_daily.py --nested`。各组不需要在登录桌面抓屏或操作输入。

| 组 | 验证内容 |
|---|---|
| `power`、`profiles` | 多电池、无设备、聚合、接电与低电量颜色、UPower 警告与百分比回退、模拟背光、外部变化与写入确认，两个功耗服务名称和能力变化 |
| `audio`、`media` | 默认路由、流音量、静音、快速拖动、外部并发修改、限制与断线。动态 MPRIS、多播放器、别名、曲目令牌、封面、进度停启和 mpv 重启 |
| `radios`、`agents` | 手动扫描、连接、配对、取消、超时、错误、服务换主、代理冲突、拒绝无关设备和敏感字段隔离 |
| `network_details`、`bluetooth_details` | 双栈网络详情、权限、并发修改、非活动连接删除、信任与撤销、移除和蓝牙音频路由 |
| `lifecycle` | 同一进程 100 次面板开关。检查任务、匹配规则、订阅、待处理调用、定时器、文件描述符、共享内存与缓冲槽释放。没有执行耗时基准 |
| `observe`、`panels`、`keys` | 按需查询、初始快照、重订阅与慢客户端隔离。无顶栏独立面板。音量、麦克风、背光、真实静音 mpv 的按键反馈，拒绝不支持的操作和只读写入 |
| `session`、`notifications`、`tray` | 私有 logind 的六种确认和取消、状态改变与权限拒绝。已有服务共存、释放、名称交接、通知历史与动作、勿扰、托盘图标更新、直接菜单、双屏独立折叠、缩放后归还焦点和快速切换 |
| `launcher`、`ime`、`clipboard` | XDG 目录覆盖、中文、模糊搜索、排序、Terminal、Desktop Actions、激活和进程回收。输入法预编辑与 UTF-8 替换。文本和图片逐字节恢复、敏感 MIME、隐私、停用释放、两种 data-control 与协议缺失 |
| `wallpaper`、`osd` | PNG、JPEG、所有背景模式、错误恢复、热插拔、按输出缩放、niri 概览及[切换途中的背景](../screenshots/native/wallpaper-switch.png)、窗口间距和边框像素。硬件状态变化触发提示、超时、指针穿透与焦点 |
| `daily`、`daily-niri`、`bindings` | 双屏 Sway 与单屏嵌套 niri。启动器、托盘、弹窗、OSD 同时可见。弹窗按钮只回到对应客户端。配置停用后释放资源。niri 加载仓库内的 KDL，验证四组面板按键与真实音量键码 |

### 可选的本机客户端

测试环境本身不依赖 Fcitx5 或 libnotify。下列路径是 X280 的已安装程序。其他机器用已有的绝对路径替换，需有 Rime 及 `luna_pinyin_simp` 方案。测试创建临时 HOME 和总线，不读取登录会话词库，不退出系统输入法。

```sh
fcitx=/run/current-system/sw/bin/fcitx5
notify=/run/current-system/sw/bin/notify-send
bash scripts/with-test-fonts.sh python3 scripts/phase3/test_fcitx.py --fcitx "$fcitx" --shots renders/verify/ime-sway
bash scripts/with-test-fonts.sh python3 scripts/phase3/test_fcitx.py --fcitx "$fcitx" --nested --shots renders/verify/ime-niri
bash scripts/with-test-fonts.sh python3 scripts/phase3/test_clients.py --fcitx "$fcitx" --notify "$notify" \
  --adwaita "/etc/profiles/per-user/$USER/share/icons/Adwaita" --shots renders/verify/clients
```

可选的 `--adwaita` 指向已安装主题目录，额外核实黑色顶栏上的键盘图标可见。嵌套 niri 中曾有一次切换输入法超时。`8cef6d2` 让用例在启动器拿到键盘焦点后继续等到 Fcitx 的输入上下文就绪，再请求切换。复测时，真实 Fcitx5 / Rime 在两种显示环境中均收到物理键码 `nihao`。预编辑时不提前过滤，选词“你好”后匹配数从 5 减为 2，逐字删除后为 3、5。退出面板释放输入。另一个 niri 用例从 `Terminal=true` 启动私有 foot，核实通知操作信号、焦点和 Fcitx5 的 StatusNotifierItem 登记、DBusMenu、退出清理。

## NixOS 与 Home Manager

在仓库根目录另开终端执行。首次构建可联网获取锁定依赖。已缓存时加 `--offline`。

```sh
nix flake check --no-write-lock-file
nix build --no-write-lock-file .
python3 scripts/check-package.py result
for f in example.toml examples/*.toml; do
    ./result/bin/ses check-config --config "$f"
done
out=$(nix build --no-write-lock-file --no-link --print-out-paths .#checks.x86_64-linux.modules)
./result/bin/ses check-config --config "$out/config.toml"
./result/bin/ses check-config --config "$out/daily.toml"
nix develop .#test -c bash scripts/with-test-fonts.sh python3 scripts/phase3/test_daily.py \
  --binary result/bin/ses --generated "$out/daily.toml"
nix develop .#test -c bash scripts/with-test-fonts.sh python3 scripts/phase3/test_daily.py \
  --binary result/bin/ses --generated "$out/daily.toml" --nested
```

仓库的 flake 检查使用真实 NixOS 模块系统及 Home Manager 的最小选项接口，不增加 flake 输入。[模块说明](../phase3/NIX.md)另给出使用真实 Home Manager 的检查入口。本次也通过 26.11 的 `9119e111` 求值并构建了相同检查，生成的日用 TOML 逐字节一致。日用测试先核对其与 `examples/daily.toml` 的解析值，再在临时 XDG 目录安装指向 Nix store 的链接。不显式指定文件启动，验证自动发现和配置替换。整个过程不激活系统或用户配置。

本机的 `nix flake check` 和 `nix build` 通过。Nix 对自定义的 `homeManagerModules` 输出给出不识别警告，故另用上述真实 Home Manager 检查。打包后的 SES 使用这份配置通过双屏 Sway 与嵌套 niri 验证。默认会话目标与合成目标生成的两种用户服务都通过了 `systemd-analyze --user --man=no --generators=no verify`。只构建 x86_64-linux，检查跳过了 aarch64-linux。正式包只安装 `bin/ses`，共 10,642,000 字节。49 个闭包路径中未检出字体和图片。包测试还验证了在没有 PATH 的环境中显式指定本地文件和缺少素材时的错误行为。文件大小不代表运行内存。

## 实机只读复核

仅在需要核对当前硬件读数时运行。第一条会访问真实系统总线、背光和音频状态，画面只来自临时 Sway。第二条在当前 Wayland 显示运行临时无顶栏实例，已有实例时跳过，退出时只清理自己启动的进程。

```sh
nix develop .#test -c bash scripts/with-test-fonts.sh python3 scripts/phase2/live.py \
  --host-read-only --binary result/bin/ses --out renders/verify/hardware.json --shots renders/verify/live
nix develop .#test -c python3 scripts/phase2/coexist.py --binary result/bin/ses
```

不需要退出原有桌面组件即可完成以上检查。没有进入实际锁定、注销、睡眠、休眠、重启或关机流程。实机结果、未执行项目和以前的测量范围分别见 [X280](X280.md)、[已知限制](KNOWN_ISSUES.md)及[历史数据](PERFORMANCE.md)。
