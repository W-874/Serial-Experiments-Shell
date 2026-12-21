# Phase 2 交接

开发分支 `feat/phase2-system-integration`，起点 `f44dc07`（origin/main）。只在本地提交。先看[环境](X280.md)和 [DESIGN.md §02–10](../../DESIGN.md)。

## 当前指令和下一步

- 用户于 2026-12-21 17:09 UTC 调整范围。**暂停全部长测、DMS 对照、多轮采样与专项优化，保留脚本及已有数据。** 不把性能测量作为目前的交付门槛。仅做功能、协议、视觉回归和必要的资源释放检查。下方测量命令仅作历史复现记录，当前不要执行。
- 已中断第一轮 niri 窗口，17:10:06 UTC 恢复 dms.service，复查 active/running 和两个进程。保留 `b16c5c4` 的两组三轮登录桌面数据。另存 [中断批次中有效的空顶栏、完整顶栏](data/paused-phase1.zip) 各一轮，逐一校验 301 个点，无完成标记。它们不代表整轮通过。niri 不计入，P2 没有正式长测。
- 先完成 M2 的真实读写和代理闭环，再直接推进 M3 的分输出壁纸、XDG 启动器与中文输入、OSD、隐私剪贴板、通知、托盘、会话管理和 NixOS / Home Manager。使用同一套 TOML 配置，不另做图形设置。不要让日用组件在共存测试中抢占当前桌面。功能验证仅在临时会话发送输入，硬件写入和会话管理操作只能指向隔离服务。

## 起点

- 接手时工作区干净。已阅读 README、设计与工程文档、脚本、示例、组件、运行时代码、测试、性能记录，逐页核对 SES-04 和渲染结果。
- 第一阶段只完成一轮，原测量版本 `9828d57`。用 `git diff --stat 9828d57..f44dc07` 核对，差异仅有报告、文档、打包和原生验证脚本、字体测试诊断。src、crates、Cargo 和 flake 输入均相同。
- 第一阶段的 `--mock` 只控制合成器适配器。设备服务始终注入 Mock。真实模式必须从空状态启动。测试中原本不带 `--mock` 的音量和亮度点击需要隔离，不能指向登录会话。
- 原版脚本要求单线程且没有子进程。多线程后需汇总 CPU、计数器与线程寿命，不能直接沿用主线程数值。

## 当前进展

M2 已接通全部六组硬件和媒体服务、两个按次授权的可选代理。M3 正在开发。长测仍按要求暂停，DMS 保持运行。

| 提交 | 移交状态 |
|---|---|
| `e50e0e8` | 原生后端、只读、独立 Mock、故障 / 权限 / 热插拔和动态启停。格式、clippy、单元 / 集成、隔离协议和 100 次开关释放检查通过。M2 Nix 包构建及闭包检查通过。授权流程只在隔离服务测试 |
| `c15a1af` | M3 会话菜单经 logind 校验，六项操作均二次确认。临时会话上的私有总线测试通过，真实会话未执行 |
| `89c252e`、`8f7b010` | 可选通知服务与信息中心、弹窗、历史、操作、勿扰。私有总线所有权冲突、原服务退出、切换与双屏测试通过 |
| `f688104`、`93ff155`、`2c5c305` | XDG 桌面项、中文检索、图标、执行和历史。私有 D-Bus 与 input-method-v2 对端已测 |
| `3179104` | StatusNotifierItem、DBusMenu 与已有 watcher 交接。动态菜单、嵌套、图标和点击操作已测 |
| `7ec7db0`、`3478b4e` | 剪贴板历史只驻留内存。文本、PNG、JPEG、敏感 MIME、手动暂停、禁用回收、两种 data-control 协议与无协议降级已测 |
| `4477e89`、`9778db8`、`94735c6` | 壁纸及 OSD 已通过双屏像素与键鼠测试。背光同时处理内核通知和外部程序写入 |
| `db2e6af` | NixOS、Home Manager 模块，先取用户再取系统的单文件配置。实际 Home Manager 26.11 隔离求值及 TOML 校验通过，未激活或更改主机配置 |

2026-12-21 18:06 UTC 补齐第 08 节状态查询和订阅，私有音频、同服务多订阅、断线重订阅通过。下一步完善第 11 节的网络详情和配置管理、蓝牙移除与音频路由、电源模式，统一验证全功能构建、安装闭包和交接文档。M3 初次 Nix 检查在旧代码编译时收到 SIGTERM，待重新执行。

在 `nix develop .#test` 内可复制以下指令。所有交互写入只发往脚本新建的总线、音频服务器或嵌套显示。末条需本机已登录，访问系统和音频只读状态，图像来自隔离桌面。

```sh
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo build --locked --examples --bin ses
bash scripts/with-test-fonts.sh cargo test --workspace --locked
cargo test --locked --lib backend::native::audio::tests::private_pulse_server -- --exact --ignored --nocapture
for test in power audio media radios agents lifecycle; do
  python3 scripts/phase2/test_$test.py --binary target/debug/ses || exit 1
done
for test in session notifications tray launcher ime clipboard wallpaper osd observe; do
  python3 scripts/phase3/test_$test.py --binary target/debug/ses || exit 1
done
python3 scripts/phase2/live.py --host-read-only --binary target/debug/ses --shots renders/m2/live --out renders/m2/hardware.json
```

以下保留最初工作树的复现记录。

原版可在独立工作树复现。已存在相应目录时直接进入，不重复创建。采样输出留在忽略目录，校验后只提交脱敏数据。

```sh
git worktree add --detach "$PWD/renders/phase1/source" f44dc07
cd renders/phase1/source
nix develop .#test
cargo build --locked --example test-seat
bash scripts/with-test-fonts.sh cargo test --workspace --locked
cargo build --locked --release
bash scripts/with-test-fonts.sh bash scripts/screenshots.sh target/release/ses ../check
bash scripts/with-test-fonts.sh python3 scripts/test-wayland.py --binary target/release/ses --shots ../wayland
python3 scripts/review.py --rendered ../check/review --panels ../check/panels --native ../wayland
```

### 原版复验与比较工具

- `00a6f88` 记录审计，`996e7f1` 固定原版测量入口。独立工作树的 fmt、clippy、39 个测试、release、Nix 包检查均通过。42 张离屏和 20 张隔离 Wayland 截图逐字节一致，几何表、协议记录和旧单轮报告可复现。Sway 与嵌套 niri 实测焦点归还、切换、热插拔和重载。原版 Cargo 和 Nix 包都在登录会话以 standalone 短时运行，无图层、无焦点、无重绘。
- 后续用户明确要求在登录桌面比较、先退出 DMS 再采样 SES。首次隔离预热提前中止，无正式点，保存在忽略目录 `renders/phase1/interrupted-before-sampling`。新批次从头执行。实机对比只挂一条 Bar，不抓屏、不发键鼠、不打开面板。DMS 的服务组与 SES 进程单独计数。DMS 运行时的成本涵盖更多功能。
- `scripts/phase2/without-dms.py` 默认只做检查。仅在获准临时退出 DMS 且不依赖其锁屏、通知等服务时使用下方 opt-in 形式。只作用于已运行的用户级 dms.service，检查前台、解锁和进程范围，退出时在 finally 中恢复。若进程被强杀，先检查 `systemctl --user is-active dms.service`，原本在运行且已停止时用 `systemctl --user start dms.service` 恢复。不会改动自启动设置。
- 有 run.json 的桌面轮次自动跳过。隔离批次以 complete 标记为准。中断时移出未完成的目录并注明原因，再执行相同命令。不要混合不同二进制文件或测量脚本的轮次。

```sh
# 从主工作树执行，确保没有其他 SES 实例和编译任务
python3 scripts/phase2/dms.py --out renders/desktop
python3 scripts/phase2/without-dms.py
python3 scripts/phase2/without-dms.py --stop-dms -- python3 scripts/phase2/desktop.py \
  --out renders/desktop --case original --binary renders/phase1/source/target/release/ses
python3 scripts/phase2/without-dms.py --stop-dms -- bash -ec \
  'cd renders/phase1/source && nix develop .#test -c bash ../../../scripts/phase2/run-baseline.sh ../perf all'
```

### 实机窗口与重试

`c617791` 引入按秒记录的实机比较工具。DMS 3 轮均收满 301 点并校验，第三轮有活动峰值，不能当作严控空闲。16:30:53 UTC 退出 DMS 后，首次登录桌面 SES 原版窗口有交互，结束时不符合仅 Bar 的条件。虽然有 301 点，也不算通过。捕获到的进程指标保存在忽略目录 `renders/desktop/rejected/original-163053-invalid-end`。16:37:01 UTC 自动恢复 dms.service，确认 active。之后的实机脚本同时检查首尾图层和中间新增辅助图层，单独保留有人操作的段，在同一实例内重试，默认最多补两段。

当前正在开发共享事件后端与 UI。适配器、受限封面解码与可信数据边界已写入工作树，待统一编译、隔离验收及实机交叉核对，不能据此判定完成。测试资源不进入正式包。登录会话仅作读取、共存和自主操作观察，任何自动化输入限一次性会话，任何模拟写入限一次性服务。

### 登录桌面的第一组实测

`add2a8f` 隔离交互段。DMS 在 16:12–16:30 UTC 完成三轮，随后退出并检查两个进程均不存在。16:38–16:56 UTC 原版 Mock 使用同一条内屏上的完整布局，连续取得三轮符合条件的数据。每轮均预热 60 秒、采样 300 秒。DMS 服务组的平均 PSS 为 232.76 MiB，单核 CPU 0.72122%，第三轮出现约 95% 的一秒峰值，原样保留。原版 SES 的平均 PSS 为 5.97 MiB，单核 CPU 0.00110%，每轮 5 次内容提交、8,320 像素损伤。一个是日常使用中的完整桌面服务，一个是静置的模拟顶栏，功能和负载不同。

`python3 scripts/phase2/evidence.py desktop1` 在不启动任何服务的情况下解包白名单文件，重新计算 1,806 个点的指标、时间跨度及边界差值。原版隔离矩阵使用 f44dc07 的采样时钟，没有逐点 CLOCK_BOOTTIME。新版时钟列可额外发现休眠。
