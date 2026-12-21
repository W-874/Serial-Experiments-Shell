# M2 与 M3 跨设备交接

开发分支 `feat/phase2-system-integration`，起点 `f44dc07`（origin/main）。此前交接已推送到该分支的 `eacb186`，继续开发时请检查 `git status -sb` 确认本地领先的提交。先看[环境](X280.md)和 [DESIGN.md §02–10](../../DESIGN.md)。

## 从这里继续

- [使用手册](../USAGE.md)说明直接运行、保留 DMS、切回 Mock 和清理测试实例。[Nix 配置](../phase3/NIX.md)提供模块导入、单一 TOML、字体与外部程序配置。[架构](ARCHITECTURE.md)记录订阅、命令与身份校验。
- [验收报告](VALIDATION.md)包含实机只读、私有服务、视觉回归和 Nix 的实际命令。先用仓库锁定的开发环境，查看本机字体条件。不要把旧机器的绝对路径、用户名或登录环境复制到当前账户。
- 长时间基准、DMS 对照、多轮采样和专项优化于 2026-12-21 17:09 UTC 暂停。17:10:06 UTC 恢复过 `dms.service`。后续按用户要求在当前登录会话停止 DMS、切换到 SES 进行日用试用，保留 DMS 原启动项。原有数据、脚本与[测量说明](PERFORMANCE.md)保留。本文下半部分的历史命令仅供溯源。
- M2 和 M3 的八项日用功能均有运行路径。试用采用临时用户服务和会话内 niri 配置，没有安装系统模块或覆盖现有 niri 文件。会话管理和设备写入测试只使用隔离服务。下一步见[手动验收顺序](KNOWN_ISSUES.md#建议的后续验收顺序)。优先在备用会话确认可信锁屏，再验证实体设备和扩展坞。
- 在新机器接手时先运行 `git status --short --branch` 和 `git log -10 --oneline`。未推送的提交只存在于本地，应连同分支转移，不能只从远端 main 恢复。保留本地未提交的改动。

## 起点

- 接手时工作区干净。已阅读 README、设计与工程文档、脚本、示例、组件、运行时代码、测试、性能记录，逐页核对 SES-04 和渲染结果。
- 第一阶段只完成一轮，原测量版本 `9828d57`。用 `git diff --stat 9828d57..f44dc07` 核对，差异仅有报告、文档、打包和原生验证脚本、字体测试诊断。src、crates、Cargo 和 flake 输入均相同。
- 第一阶段的 `--mock` 只控制合成器适配器。设备服务始终注入 Mock。真实模式必须从空状态启动。测试中原本不带 `--mock` 的音量和亮度点击需要隔离，不能指向登录会话。
- 原版脚本要求单线程且没有子进程。多线程后需汇总 CPU、计数器与线程寿命，不能直接沿用主线程数值。

## 当前进展

M2 已接通全部六组硬件和媒体服务、两个按次授权的可选代理。M3 八项日用功能均有运行路径。长测仍按要求暂停。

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

- `69bedad` 增加按需状态查询和订阅。私有音频、同服务多订阅、断线重订阅和慢客户端保护均已测。
- `4ba59c6` 支持网络双栈、DNS、网关、受权限和版本约束的配置编辑，蓝牙移除和音频路由，电源模式。修复首次查询时系统总线尚未打开造成的误报。协议与操作只在私有环境验证。
- `b53e039` 增加 [daily.toml](../../examples/daily.toml)。双屏合成桌面可同时显示启动器、OSD、托盘和通知。先显示通知再开启动器，按钮仍能点击，焦点留在编辑器。禁用后台模块后释放线程和订阅。
- `301b2c2` 增加 `ses key` 硬件键白名单，服务确认后返回，失败不重放。已验证私有音频、模拟背光与静音 mpv。niri 示例通过本机配置校验，未安装。
- `0735b4e` 麦克风、日历、播放器支持无顶栏单独打开。断开媒体后进度计时器关闭。`159c5fd` 对超大输出单屏回退到底色。
- `c1e0148` 增加统一功能测试入口和系统只读交叉检查。`6b4743e` 保留既有几何并新增 1.5 倍图像。`f61d6bb` 在 Nix 检查中核对日用 TOML 往返。`4ae9649` 更新依赖清单。
- `722df07` 增加 Fcitx5 / Rime 拼音实测。`a888f01` 通过私有 BlueZ 验证信任、撤销与拒绝路径。`349f7c7` 修复座席热插拔或快速重启时按键映射晚于焦点事件的情况。`c699bae` 记录可信锁屏器接入方式。
- `9b20d88` 让剪贴板清空测试等待重绘后的命中区域。`5084fdc` 和 `9494e7d` 让日用组合进入双屏 Sway、嵌套 niri 和实际 Home Manager 链接。`9ca6893` 验证真实 foot、libnotify 与 Fcitx5 托盘。
- `731edc1` 与 `25b050a` 修复配置链接首次创建、断链及目录替换时遗漏事件的问题，拒绝管道并检查旧目录监听回收。`d9d51bd` 让帮助信息和实际 IPC 名称来自同一套定义。`a58c052` 用外层私有键盘验证日用 niri 快捷键和音量反馈。

- `0041b53` 补充 20 张实际截图、架构与范围说明，`9a987e7` 让完整 Home Manager 检查导出两份可独立验证的服务文件。默认目标及合成目标的用户单元均通过 systemd 的静态校验。当时 DMS 正常运行。

### 日用试用反馈

- `d0f01e2`、`2710093`、`9804cdc`、`5449c1d` 提供[仅壁纸规则](../phase3/wallpaper.kdl)和[独立 niri 样式](../phase3/niri.kdl)。样式使用 4 像素间距和 2 像素直角边框。可通过 niri 的 include 在现有配置后按需加载。已检查工作区切换途中和概览中的实际像素。
- `d97a38d`、`0ae532d` 修复 Nix 多目录、图标主题继承、SVG、运行时 PNG 和单色图标。只读检查 40 个本机桌面项，全部解析到图标。仅记录总数。
- `fefcf96`、`4600e2f` 将图标和百分比整体居中，按外部供电及低电量警告着色。全图像素回归覆盖所有顶栏槽位。
- `939a64e`、`89b9f58` 改为从图标直接打开应用菜单。每个输出独立折叠，只有隐藏项需要先进入列表。私有总线验证图标更新、迟到的菜单回复、两种宽度并存和拔屏。
- `3f507c9` 单独跟踪托盘图标列表变化。第一份菜单返回前可以直接点击另一个图标，旧行仍会失效。测试在收到菜单请求时立即发出第二次点击。
- `8cef6d2` 在真实输入法用例中等待 Fcitx 确认输入上下文，再切换到 Rime。Sway 和嵌套 niri 均验证了候选、中文提交和面板关闭后的焦点归还。

## 在干净检出中复验

```sh
nix build . --no-write-lock-file
nix flake check --no-write-lock-file
python3 scripts/check-package.py result
nix develop .#test
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo build --locked --examples --bin ses
bash scripts/with-test-fonts.sh cargo test --workspace --locked
cargo test --locked --lib backend::native::audio::tests::private_pulse_server -- --exact --ignored --nocapture
cargo build --locked --release --bin ses
bash scripts/with-test-fonts.sh bash scripts/test-native.sh target/release/ses renders/m3/native
```

23 组私有集成检查已通过。宿主只读核对、真实输入法等可选用例和全部视觉命令单列在[验收报告](VALIDATION.md)。切勿把登录桌面、当前会话总线和真实音频端口交给写入脚本。

## 转到其他机器

可直接复制完整 Git 仓库，也可以使用随交付提供的单分支 Git bundle。在接收端，把归档与它的 SHA-256 文件放在同一目录。以下命令会新建目录，不影响已有检出。

```sh
sha256sum -c ses-m2-m3.bundle.sha256
git clone -b feat/phase2-system-integration ./ses-m2-m3.bundle Serial-Experiments-Shell
cd Serial-Experiments-Shell
git status --short --branch
git log -1 --oneline
nix build . --no-write-lock-file
```

归档包含此分支可达的提交、源代码、设计稿、已有测量归档和验收画面。项目字体、主机配置、Nix store、构建缓存及忽略目录不在归档内。首次构建需可用的依赖缓存或联网。通过 bundle 克隆时 Git 的 `origin` 为归档路径。需要读取上游时，可将项目原仓库另加为 `upstream`。不要自动推送或合并。

## 历史接手和测量记录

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
# 这是已暂停的历史流程，本轮不要执行
python3 scripts/phase2/dms.py --out renders/desktop
python3 scripts/phase2/without-dms.py
python3 scripts/phase2/without-dms.py --stop-dms -- python3 scripts/phase2/desktop.py \
  --out renders/desktop --case original --binary renders/phase1/source/target/release/ses
python3 scripts/phase2/without-dms.py --stop-dms -- bash -ec \
  'cd renders/phase1/source && nix develop .#test -c bash ../../../scripts/phase2/run-baseline.sh ../perf all'
```

### 实机窗口与重试

`c617791` 引入按秒记录的实机比较工具。DMS 3 轮均收满 301 点并校验，第三轮有活动峰值，不能当作严控空闲。16:30:53 UTC 退出 DMS 后，首次登录桌面 SES 原版窗口有交互，结束时不符合仅 Bar 的条件。虽然有 301 点，也不算通过。捕获到的进程指标保存在忽略目录 `renders/desktop/rejected/original-163053-invalid-end`。16:37:01 UTC 自动恢复 dms.service，确认 active。之后的实机脚本同时检查首尾图层和中间新增辅助图层，单独保留有人操作的段，在同一实例内重试，默认最多补两段。

### 登录桌面的第一组实测

`add2a8f` 隔离交互段。DMS 在 16:12–16:30 UTC 完成三轮，随后退出并检查两个进程均不存在。16:38–16:56 UTC 原版 Mock 使用同一条内屏上的完整布局，连续取得三轮符合条件的数据。每轮均预热 60 秒、采样 300 秒。DMS 服务组的平均 PSS 为 232.76 MiB，单核 CPU 0.72122%，第三轮出现约 95% 的一秒峰值，原样保留。原版 SES 的平均 PSS 为 5.97 MiB，单核 CPU 0.00110%，每轮 5 次内容提交、8,320 像素损伤。一个是日常使用中的完整桌面服务，一个是静置的模拟顶栏，功能和负载不同。

`python3 scripts/phase2/evidence.py desktop1` 在不启动任何服务的情况下解包白名单文件，重新计算 1,806 个点的指标、时间跨度及边界差值。原版隔离矩阵使用 f44dc07 的采样时钟，没有逐点 CLOCK_BOOTTIME。新版时钟列可额外发现休眠。
