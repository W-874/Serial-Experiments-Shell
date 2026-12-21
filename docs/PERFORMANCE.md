# Phase 1 性能测量

本文保留第一阶段的版本和结果。后续进展见[X280 已保留数据和当前暂停范围](phase2/PERFORMANCE.md)。

[单轮明细](performance/RESULTS.md) · [原始记录](performance/raw) · [按字体族启动](performance/startup.jsonl) · [按文件路径启动](performance/startup-direct.jsonl) · [字体解析](performance/font-cost.jsonl) · [测量脚本](../scripts/bench.py) · [核验与制表](../scripts/report.py)

## 结果

**已停止采样，只报告完整的第一轮。** 每个场景预热 60 秒、连续采集 300 秒。第二轮中途停止，其数据未纳入汇总。元数据里的 rounds=3 是原计划。本轮观察值低于单屏静置的 80 MiB 和单核 1% 目标，但未完成第 9 节要求的三轮，无法据此判定正式达标或估计跨轮波动。

| 场景 | 平均 PSS（KiB） | 单核 CPU 均值 | 应用唤醒 | 内容帧 |
|---|---:|---:|---:|---:|
| 空 Bar | 3392.88 | 0% | 0 | 0 |
| 完整 Bar | 5500.52 | 0.000219% | 10 | 5 |
| niri 事件流 | 5579.54 | 0.000302% | 10 | 5 |
| 信息中心播放 | 7837.38 | 0.014251% | 610 | 305 |
| 暂停 | 7754.76 | 0.000275% | 10 | 5 |
| 关闭 | 6720.66 | 0.000276% | 10 | 5 |
| 加屏前 | 5347.56 | 0.000253% | 10 | 5 |
| 双屏 | 5612.98 | 0.000294% | 10 | 10 |
| 拔屏后 | 5494.11 | 0.000229% | 10 | 5 |

- 完整 Bar 和 niri 各更新了 5 次时钟，合计各 8,320 个受损像素，正好是 5 × 64 × 26。播放器暂停后取消进度定时器。关闭面板时共享缓冲池从 2,012,224 字节降至 284,160 字节。
- 加屏后 PSS 增加 265.42 KiB，拔屏后仍比加屏前高 146.55 KiB。共享池容量恢复单屏值，PSS 还受已加载字形、分配器留存与共享页影响。
- [100 次开关](performance/raw/1-outputs/cycles.jsonl)中，每次关闭后均保留 1 个表面、2 个槽位、12 个文件描述符和 1 个分钟定时器。字形从基线 92 增至 185。前十次、最后十次平均 PSS 分别为 6,439.8、6,535 KiB。末段没有持续增长，但单轮观察不能排除长期泄漏。

## 适用范围

- 测量主机为 x86_64，Intel Core i7-9700KF，8 个逻辑 CPU，系统报告内存 32,793,984 KiB。NixOS 26.11.20261219.278fc09，Linux 6.18.68。设备服务均为确定性 Mock。未测量实体 X201、X230、X280、独立显卡多屏、功耗、显存或电池续航。
- 使用 Sway 1.12 的 headless 后端与 Pixman，另在该私有会话内运行 niri 26.04 的 winit 后端，要求软件 GL。单屏 1366 × 768，1 倍缩放。双屏额外添加 1920 × 1080，1.25 倍缩放，逻辑尺寸 1536 × 864。所有正式场景有虚拟指针和键盘。通过新建临时运行目录与用户会话隔离。
- [首批元数据](performance/raw/1-bar/meta.json)记录硬件、内核、工具链、字体文件名、参数与散列。用 flake devShell 中的 rustc 1.99.1 和 Cargo 1.99.0 执行 `cargo build --locked --release`，thin LTO、单个 codegen unit、去除调试信息，无针对本机的 CPU 参数。测量使用提交 `9828d5720de5` 的 5,449,280 字节 ELF 副本，SHA-256 为 `0b8258128f0fb1a6a3ece5df2c94d2fdb60c5361c372d3e0dc38a88aea2de940`。所有批次均核对同一二进制。
- 本地字体由隔离会话内的系统 `fc-match` 选择，分别为 JetBrains Mono 2.304（OTF）、Noto Sans CJK SC 2.004 和 JetBrainsMono Nerd Font 3.5.0+2.304。视觉基线单独选定 JetBrains Mono 的 TTF 文件。两组都使用本机已有字体。没有传入自定义封面，未启用附近分享。
- 长测使用本地时钟。没有清页缓存、锁频或修改内核设置。测试机同时承担常规工作，页共享、缓存、调度和其他进程的变化都会影响 PSS 和峰值。小幅差异应结合原始序列阅读。
- 单独检查了 x86_64 的 Nix 安装包。仅有 `bin/ses` 一个 5,362,592 字节的文件。`nix path-info --size --closure-size` 给出的包与闭包 NAR 大小分别为 5,363,072 和 72,837,392 字节。16 个运行时存储路径中未发现字体、PNG、JPEG、WebP 或 SVG 文件。这些是打包尺寸，单独记录，不计入常驻内存。

## 每轮怎么测

每项先预热 60 秒，再连续采样至少 300 秒。读取一次初值，此后以单调时钟为基准每秒取样一次，含尾点共 301 个样本。三个批次均独立重建临时环境，每批按固定顺序执行，本轮覆盖 9 个采样窗口、2,709 个采样点。

| 批次 | 窗口 | 操作与进程关系 |
|---|---|---|
| `bar` | `empty` → `full` | 先保留一条没有任何入口的 26 高 Bar，通过原子替换配置恢复完整 Bar。二者共用同一进程 |
| `bar` | `niri` | 全新的嵌套 niri 会话和 SES 进程。不带 `--mock`，运行一个标题为 `SES-Idle` 的终端。先确认真实事件流和窗口标题，再预热。设备仍为模拟 |
| `hub` | `playing` → `paused` → `closed` | 新进程打开信息中心，确认键盘焦点和进度定时器。点击暂停后保持面板打开。最后关闭并等待只剩 Bar。三项共用进程，可比较暂停和释放面板的影响 |
| `outputs` | `single` → `dual` → `unplugged` | 新进程单屏起步。添加不同缩放的第二屏，等待两个 Bar 都已映射。拔除第二屏后在原进程复测。三项配对计算增量 |
| `outputs` | 循环开关 | 同一进程先取关闭基线，再打开和关闭信息中心 100 次。每次等待面板、外部输入层和共享缓冲出现，确认关闭后只剩一个表面。采集 PSS、FD、字形、槽位、池容量、计时器与订阅。本轮共 100 次开关和 101 条记录 |

每次启动和停止均限于测试进程。早期试采和切换系统字体前的结果全部排除。报告只读取上表对应的完整批次，校验二进制和采样脚本散列、采样时长、场景标记、窗口计数与逐秒记录。原始记录里没有用户窗口标题。

## 指标定义

| 指标 | 读数与限制 |
|---|---|
| PSS | 只取 `/proc/<pid>/smaps_rollup` 的 `Pss`。每个采样点检查 SES 恰有一个任务、没有子进程，否则脚本失败。当前构建该值即常驻进程树合计。每个窗口报告 301 个点的算术平均和最大值，1 MiB = 1024 KiB。离散采样可能错过瞬态峰值 |
| CPU | 取 `/proc/<pid>/schedstat` 首列累计运行纳秒数的差。除以对应单调时钟间隔，乘 100 得到单核百分比。轮次汇总使用总运行时间除以总采样时间，峰值为所有相邻样本区间中的最大占比 |
| 唤醒 | `ses stats` 的 `wakeups` 是应用从 calloop 等待返回的次数。窗口首尾各请求一次，差值扣除首个请求所在的一次循环。逐秒读 procfs 不向 SES 发命令。另取 `/proc/<pid>/status` 的自愿与非自愿上下文切换差值。当前内核未暴露该任务的 `nr_wakeups`，未测硬件唤醒、中断数或整机深度睡眠 |
| 内容帧 | Bar、面板和提示有 damage 的缓冲提交数，按表面计。一次用户操作可能提交多个表面。初始空提交、仅移动位置和上传透明输入层单独处理。辅助层附着单列。帧回调也可能使事件循环返回，但不会自行驱动下一帧 |
| 受损像素 | 发给 `wl_surface.damage_buffer` 的物理像素矩形面积之和。复用旧槽位时为修复旧内容可能多画。该数不代表合成器总工作量 |
| 共享池 | 客户端当时持有的 SCTK SlotPool 逻辑容量，按字节记录。它有助于定位缓冲释放情况，不能与 PSS 相加。关闭面板后字体缓存、库和分配器仍可保留已触及的页 |

短暂启动的三个 `fc-match` 进程在首帧提交前已经退出，开销单独测量。模拟设备后端没有工作进程，没有常驻辅助进程。合成器、背景、测试输入设备、foot、Python 驱动和临时 `ses stats` 客户端由测试框架单独启动，均不属于 SES 进程树。客户端只在采样窗口外或边界发请求，未把这些进程的内存算进 SES。

## 启动口径

[启动脚本](../scripts/startup.py)先按系统字体族名跑 20 次，再用同一组系统文件的绝对路径跑 20 次。每组交替创建有输入设备和无输入设备的全新测试会话，各 10 次。完整 Bar 使用 `--mock --fixed-time`，进程启动约一秒后验证只提交了一帧。计时从进入 `wayland::run` 到第一次提交有内容的缓冲，包括配置、Wayland 连接、字体初始化与软件绘制。它不包括之前的程序加载、命令行解析、合成器呈现或显示器扫描。没有清除系统缓存，不能据此推算冷开机时间。

| 条件 | 首次提交中位数 | 最快 / 最慢 | 约 1 秒时 PSS 中位数 |
|---|---|---|---|
| 字体族，有虚拟键盘与指针 | 36,350 µs | 35,372 / 38,615 µs | 5,163 KiB |
| 字体族，无输入设备 | 34,866 µs | 33,010 / 36,801 µs | 4,966 KiB |
| 文件路径，有虚拟键盘与指针 | 3,289 µs | 3,051 / 3,598 µs | 5,162 KiB |
| 文件路径，无输入设备 | 1,637 µs | 1,492 / 1,877 µs | 4,965 KiB |

按绝对路径声明文件时，测试工具在启动 SES **之前**查好路径。两种配置启动后的 PSS 中位数相差 1 KiB。为估计按族名查找的成本，[查询脚本](../scripts/font-cost.py)在相同类型的临时会话中对每个字体族做 10 对独立查询。每对先记录直接调用的单调时钟耗时和 `wait4` 的用户态及内核态 CPU 时间，再用 GNU time 的 `%M` 另测一次峰值 RSS，核对两次返回同一文件。这样避免把 Python 进程在 exec 前的内存高水位误算成字体查询峰值。该结果只描述独立调用，不能与 SES 的 PSS 相加。

三个字体族的独立查询耗时中位数分别为 11.307、11.282、11.272 ms，30 个峰值 RSS 读数均为 8,744 KiB。查询按顺序运行。带虚拟输入设备的两组启动中位数相差 33.061 ms，与独立查询的耗时量级一致。常用配置可直接声明系统字体文件，但 Nix store 的路径随包升级可能改变。

## 复现

仅从已保存的单轮数据生成明细，以下命令不会启动合成器或采样。

```sh
python3 scripts/report.py --first-round > /tmp/ses-results.md
```

下列命令仅供将来主动复测完整三轮。测试需要 Linux procfs、Sway 的无头后端、可用于嵌套 niri 的 Mesa EGL、系统的 `fc-match` 与可匹配的字体。另用 GNU time 测量查询进程的峰值 RSS。输出目录与启动文件必须是新路径。命令只在临时 Wayland 会话内打开窗口。

```sh
nix develop .#test
cargo build --locked --release
cargo build --locked --example test-seat
unset SES_FONT SES_ICON_FONT SES_CJK_FONT SES_VERIFY_GOLDENS
python3 scripts/startup.py --binary target/release/ses --out renders/perf/startup.jsonl
python3 scripts/startup.py --binary target/release/ses --direct --out renders/perf/startup-direct.jsonl
python3 scripts/font-cost.py --binary target/release/ses --out renders/perf/font-cost.jsonl
python3 scripts/bench.py --binary target/release/ses --out renders/perf/raw
python3 scripts/report.py --raw renders/perf/raw --startup renders/perf/startup.jsonl > renders/perf/RESULTS.md
```

长任务也可在相同的 Git 提交、构建和环境下按批运行。下面的循环替换上面的 `bench.py` 单次命令。单个批次耗时约 18 分钟。不要并行运行多个批次，以免待测二进制相互分摊代码页。中断后把不完整的批次目录单独移走，再只重跑该轮该批次。

```sh
for round in 1 2 3; do
  for batch in bar hub outputs; do
    python3 scripts/bench.py --binary target/release/ses --out renders/perf/raw \
      --round "$round" --batch "$batch" || exit 1
  done
done
```
