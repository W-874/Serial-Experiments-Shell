# 性能实测

[English](README.md) · [开发指南](../development/README.zh-CN.md) · [基准工具](../../benchmarks/README.md)

**下表保留的是历史实测数据。** 两次测量对应 v0.1.0 发布前的 [aebf27d](https://github.com/W-874/Serial-Experiments-Shell/commit/aebf27d72b77660fe69dd81cff1988ae8118662a) 和 [ae32acd](https://github.com/W-874/Serial-Experiments-Shell/commit/ae32acdd2d6cf4b63998d34855234a34916ad73d)。这些数字只反映一台机器在指定模拟负载下的表现。要了解发布版或自用配置的开销，请按文末步骤重新测量。

在 `ae32acd` 上，纯时钟和日用配置的空闲 PSS 中位数分别为 8,468 KiB 和 11,369 KiB。两个版本之间最明显的变化来自指针处理。在时钟内移动 4,092 次，旧版已经能通过损伤检查避免重绘，新版复用已接收的布局，又省去了 4,092 次界面构建。跨控件移动仍会切换悬停状态，拖动保留捕获目标，点击和滚动重新验证当前状态。代价是每个交互图层要保留一份命中区域列表。同一批改动也让中英文混排缓存压力测试的耗时中位数增加了 10.9%。

## 测试条件

- **主机** — NixOS 26.11、Linux 6.18.68、Intel Core i7-9700KF（8 核）、31 GiB 内存、RTX 2060。每轮的每个场景各用一个新的无头 Sway 1.12 会话，以 1366 × 768 软件渲染。测试未计入驱动物理显示器的开销。
- **构建** — Rust 1.99.1、锁定依赖、Cargo release 配置、thin LTO、单个代码生成单元、剥离调试信息。[字体脚本](../../scripts/with-test-fonts.sh)按文件哈希核对 JetBrains Mono、JetBrainsMono Nerd Font 和 Noto Sans CJK SC。两个提交各跑三轮，顺序执行，期间无并行构建或其他测试。宿主机后台负载及 CPU 频率未固定。
- **服务** — 空闲场景使用原生后端，连接私有 D-Bus 会话总线和系统总线、模拟服务及 PulseAudio 虚拟设备。当时没有可用背光。[基准脚本](../../benchmarks/run.py)创建临时主目录和运行时目录。采样范围限于单个进程的全部线程，不含外部服务、测试客户端和合成器。采样时若发现子进程就会报错，在两次采样间启动并退出的短命辅助进程仍可能遗漏。

| 空闲场景 | 测试内容 |
| --- | --- |
| `clock` | 只在中间放置时钟。脚本在启动时检查服务订阅数为零。 |
| `minimal` | 时钟、音量、电池，以及合成器能提供数据时显示的工作区。 |
| `full` | [完整顶栏](../../examples/full.toml)，启用原生服务监听和通知。 |
| `daily` | [日用配置](../../examples/daily.toml)，包括托盘、隔离会话内的剪贴板历史、OSD 和纯色壁纸。 |
| `waybar` | Waybar 0.16，使用 26 px 高的顶栏，只放一个时钟。A 和 B 是在两个阶段分别复测同一份 Waybar 构建，只与 SES 的 `clock` 场景对照。 |

由于无法为 DMS 建立功能相当的隔离进程组，未列入对比。`ae32acd` 的第 3 轮 `minimal` 首次运行时出现 3.63 秒的采样间隔，超过 2 秒上限。当时单独保留了异常记录，按相同参数重跑了整轮。下表只统计通过完整性检查的轮次。

## 怎样读表

[采样脚本](../../benchmarks/metrics.py)在空闲阶段每秒读取一次 Linux procfs，包括起止两个采样点。每轮预热 10 秒，接着采样 300 秒，共 301 个读数。表中各项取三轮中位数。内存单位为 KiB，先求每轮均值，PSS 括号内是三轮均值的范围。

| 指标 | 含义 |
| --- | --- |
| PSS | `smaps_rollup` 中按比例分摊的驻留内存。多个进程映射同一共享页时，每个进程只计入相应份额。启动使用相同动态库的其他程序也可能改变 PSS。 |
| RSS | 进程映射的全部驻留内存。将多个进程的 RSS 相加可能重复计算共享页。 |
| 私有 | `Private_Clean` 与 `Private_Dirty` 之和，有助于区分私有分配和共享页。 |
| CPU | 进程 CPU 时钟包括采样期间已经退出的线程所消耗的时间。CPU 百分比等于 CPU 时间除以单调时钟经过的时间再乘 100，100% 对应一个逻辑核心。采样器和同进程测试服务的 CPU 耗时单列。空闲时几毫秒的差异不足以得出结论。 |
| 线程、FD | 从 `/proc` 读取的任务数和打开的文件描述符数。关注面板打开和关闭后的变化，以及反复开关后是否持续增长。 |
| 自愿与抢占切换 | 观测到的各线程上下文切换之和，包括等待输入和被调度器抢占。 |

## 空闲结果

| 场景 | 版本 | PSS | RSS | 私有 | CPU ms | CPU % | 线程 | FD | 自愿与抢占切换 | 事件分发 | 采样器 ms |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| clock | aebf27d | 8659 (8657–8676) | 12644 | 7974 | 2.620 | 0.000873 | 1.00 | 17 | 10 / 0 | 10 | 647 |
| minimal | aebf27d | 11012 (10861–11066) | 15883 | 9992 | 1.915 | 0.000638 | 3.00 | 27 | 11 / 0 | 11 | 861 |
| full | aebf27d | 11331 (11328–11345) | 16369 | 10332 | 1.837 | 0.000612 | 3.00 | 30 | 10 / 0 | 10 | 841 |
| daily | aebf27d | 11425 (11420–11453) | 16472 | 10424 | 1.725 | 0.000575 | 4.00 | 34 | 10 / 0 | 10 | 901 |
| waybar | A | 33121 (32830–35427) | 56092 | 27689 | 7.283 | 0.002428 | 8.02 | 15 | 15 / 0 | – | 1627 |
| clock | ae32acd | 8468 (8463–8474) | 12443 | 7781 | 2.882 | 0.000961 | 1.00 | 17 | 10 / 0 | 10 | 822 |
| minimal | ae32acd | 10937 (10930–10940) | 15789 | 9912 | 2.384 | 0.000795 | 3.00 | 27 | 10 / 0 | 10 | 1122 |
| full | ae32acd | 11337 (11329–11348) | 16344 | 10308 | 2.569 | 0.000856 | 3.00 | 30 | 10 / 0 | 10 | 951 |
| daily | ae32acd | 11369 (11364–11448) | 16370 | 10348 | 2.443 | 0.000814 | 4.00 | 34 | 10 / 0 | 10 | 1281 |
| waybar | B | 32784 (32780–32873) | 55849 | 26760 | 10.173 | 0.003391 | 8.02 | 15 | 15 / 0 | – | 1758 |

### 从一次事件到一次重绘

`dispatches` 统计事件循环的分发次数，扣除一次空闲统计查询，其中包含必要工作。测试没有区分无效唤醒，也没有测量功耗。`frameBuilds` 和 `sceneBuilds` 分别统计界面帧和绘制场景的构建次数，一帧可能涉及多个场景。`draws` 统计光栅化次数，`frames` 统计带损伤区域的内容提交次数。复用缓冲区时两者可能不同。`damagePixels` 是所提交矩形的总面积，包括矩形内未变化的像素。

下表首帧时间单位为毫秒，渲染缓存负载（`cacheBytes`）和共享内存映射（`shmBytes`）单位为字节，末两列为服务订阅和连接数。缓存和共享内存只反映部分分配，与驻留内存有重叠，不能再加到 PSS 或 RSS 上。

| 场景 | 版本 | 首帧 ms | 界面构建 | 场景 | 绘制 | 提交 | 损伤像素 | 缓存 | 共享内存 | 订阅 | 连接 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| clock | aebf27d | 3.206 | 5 | 5 | 5 | 5 | 8320 | 1758 | 284160 | 0 | 0 |
| minimal | aebf27d | 14.487 | 6 | 6 | 5 | 5 | 8320 | 3902 | 284160 | 2 | 1 |
| full | aebf27d | 18.474 | 5 | 5 | 5 | 5 | 8320 | 6234 | 284160 | 6 | 2 |
| daily | aebf27d | 3.796 | 5 | 10 | 5 | 5 | 8320 | 6483 | 284224 | 7 | 2 |
| clock | ae32acd | 4.005 | 5 | 5 | 5 | 5 | 8320 | 1674 | 284160 | 0 | 0 |
| minimal | ae32acd | 3.755 | 5 | 5 | 5 | 5 | 8320 | 3902 | 284160 | 2 | 1 |
| full | ae32acd | 3.938 | 5 | 5 | 5 | 5 | 8320 | 6238 | 284160 | 6 | 2 |
| daily | ae32acd | 4.712 | 5 | 5 | 5 | 5 | 8320 | 6234 | 284224 | 7 | 2 |

## 交互

每个版本跑三轮，每轮预热 4 秒。采样脚本在固定交互序列前后读取进程计数器，结束前留出 80 毫秒等待状态稳定。CPU 毫秒数包括 IPC 处理及这段时间内的工作，括号内为范围。事件合并会改变每轮的工作量，比较耗时时也要核对实际收到的移动事件和完成的操作。辅助提交包括面板外点击捕获。

- **Mock** — `pointer` 的两种移动模式各向 Sway 发送 4,092 个请求，每次收到确认后等待 500 微秒。`same` 在提示出现后留在时钟区域，`sweep` 横扫顶栏。`sliders` 用虚拟指针拖动音量和亮度滑块。
- **原生后端** — `panels` 依次开关信息中心、音频和控制中心面板，各 21 次。`desktop` 包括通知替换、隔离剪贴板、启动器中文搜索、NetworkManager、BlueZ 和 MPRIS 突发事件、调色板重载及 1.25 倍缩放的第二块屏幕。输入中文搜索词未覆盖输入法预编辑和提交过程。

| 场景 | 版本 | CPU ms | 移动 | 界面构建 | 场景 | 绘制 | 提交 | 辅助 | 损伤像素 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| same | aebf27d | 465.05 (434.86–480.10) | 4092 | 4092 | 4092 | 0 | 0 | 0 | 0 |
| sweep | aebf27d | 519.78 (296.86–519.79) | 4092 | 4134 | 4134 | 36 | 39 | 0 | 163566 |
| panels | aebf27d | 223.74 (77.40–309.15) | 0 | 607 | 971 | 74 | 86 | 63 | 7261754 |
| audio | aebf27d | 15.37 (14.92–19.74) | 28 | 82 | 82 | 17 | 17 | 1 | 139296 |
| brightness | aebf27d | 14.30 (11.72–14.39) | 28 | 82 | 82 | 17 | 17 | 1 | 90612 |
| desktop | aebf27d | 129.05 (95.56–149.83) | 0 | 362 | 561 | 47 | 50 | 2 | 1040563 |
| same | ae32acd | 279.49 (271.79–288.42) | 4092 | 0 | 0 | 0 | 0 | 0 | 0 |
| sweep | ae32acd | 311.24 (293.78–321.19) | 4092 | 41 | 41 | 36 | 39 | 0 | 163566 |
| panels | ae32acd | 103.67 (86.84–132.36) | 0 | 605 | 605 | 72 | 78 | 63 | 7227330 |
| audio | ae32acd | 15.96 (8.04–16.29) | 28 | 81 | 81 | 17 | 17 | 1 | 139296 |
| brightness | ae32acd | 9.60 (9.57–14.00) | 28 | 81 | 81 | 17 | 17 | 1 | 90612 |
| desktop | ae32acd | 126.21 (117.48–137.69) | 0 | 348 | 353 | 47 | 50 | 2 | 1009815 |

### 延迟（毫秒）

按中位数、最近秩 P95、最大值排列。JSON 中以 `Us` 结尾的值均已从微秒换算为毫秒。每个面板首次打开 3 次、重复 60 次，计到观测到键盘焦点，包含轮询成本。启动记录首个进程和同会话 4 次重启，保留系统页缓存。Mock 启动分别列出进程内首帧和外部观测耗时。指针指标记录 100 次 Mock 移动回调至提交损伤区域，不含设备传输、合成显示和屏幕扫描。保留全部样本。

| 场景 | 版本 | 首次 | 重复 |
| --- | --- | --- | --- |
| hub | aebf27d | 11.719 / 11.721 / 11.721 | 4.329 / 8.235 / 8.823 |
| audio | aebf27d | 8.200 / 8.485 / 8.485 | 3.951 / 6.222 / 7.533 |
| control-center | aebf27d | 5.096 / 5.447 / 5.447 | 2.495 / 4.932 / 8.221 |
| firstFrameUs | aebf27d | 7.922 | 15.884 / 16.052 / 16.052 |
| observedLaunchUs | aebf27d | 32.375 | 34.769 / 34.831 / 34.831 |
| pointerCommitUs | aebf27d | – | 0.116 / 0.142 / 0.321 |
| hub | ae32acd | 3.551 / 3.599 / 3.599 | 2.361 / 3.784 / 4.397 |
| audio | ae32acd | 2.013 / 2.067 / 2.067 | 2.017 / 3.134 / 4.237 |
| control-center | ae32acd | 1.382 / 1.433 / 1.433 | 1.726 / 2.317 / 3.345 |
| firstFrameUs | ae32acd | 6.929 | 14.431 / 15.684 / 15.684 |
| observedLaunchUs | ae32acd | 32.567 | 34.038 / 34.634 / 34.634 |
| pointerCommitUs | ae32acd | – | 0.084 / 0.098 / 0.155 |

## 资源生命周期与取舍

- 同控件内的 CPU 耗时为 465.05 → 279.49 毫秒。`ae32acd` 的 Daily 先核对实际提交的前台缓冲区，再决定是否构建壁纸场景。缩放重置、失效和图片替换仍会重绘。其他全局更新仍可能重建无关顶栏。单一损伤矩形可能包含未改变的像素。缺少 viewporter 时，捕获面板外点击仍需全逻辑尺寸的透明缓冲区。更复杂的区域调度需要更大负载的证据。
- 中英文混合压力测试以 1.25 倍渲染 3,000 个不同标签及一个重复标签。三轮耗时中位数为 131548 → 145847 微秒，中位数增加 10.9%，两组范围重叠。渲染 2,048 条后，观测到的最少掩膜数从 61 增至 1,536。保留此方案是为了限制内存并避免清空全部缓存。像素和均为 16,061,778,849。`ae32acd` 中，标签、字形掩膜和启动器图标在达到上限时分批淘汰近期少用的条目。负载上限分别为 1 MiB、4 MiB 和 512 KiB。代价是维护访问记录。哈希表、字体映射、活跃图片和整形引擎内部资源另计。旧策略在达到 2,048 个条目后清空全部掩膜。
- 面板第 1、6、21 轮关闭后，PSS 中位数为 14138 → 14998 → 15024 KiB，共享内存映射 284224 → 284224 → 284224 字节，文件描述符 34 → 34 → 34，线程 4 → 4 → 4。关闭后图层、订阅和匹配规则数量均恢复。另一次 Daily 连续空闲 900 秒，PSS 为 11389–11457 KiB，线程 4，文件描述符 34，带损伤提交 15 次。更长期的实际设备会话仍需验证。
- Cargo release 二进制大小为 11285744 → 11309864 字节。使用锁定的 flake 单独测得 Nix 运行时闭包为 144559816 → 144588288 字节。

## 测量自己的构建

准备一个能读取 procfs 的 Linux Git 工作区。第一行命令进入[测试开发环境](../development/README.zh-CN.md)，后续命令都在仓库根目录的同一个 Bash 会话里执行。先跑一次短测试检查环境。几秒钟的采样可能错过所有时钟更新。每次运行都要指定新的 `--out` 路径。

```sh
nix develop .#test
cargo build --locked --release --bin ses
cargo build --locked --example test-seat
OUT=$(mktemp -d ../ses-bench.XXXXXXXX)
printf '%s\n' "$OUT"
bash scripts/with-test-fonts.sh python3 benchmarks/run.py \
  --out "$OUT/smoke" --cases clock daily pointer panels \
  --rounds 1 --warmup 2 --seconds 3 --cycles 2 --moves 200
```

### 测量一份顶栏配置

用当前 release 构建进行三轮各五分钟的空闲采样。可以使用 [compact.toml](../../examples/compact.toml)，也可换成自己信任且会显示顶栏的配置。脚本将 TOML 复制到临时目录，相对路径也会从那里解析，测试图片请使用绝对路径。私有服务仍提供模拟数据。可通过 `results.json` 中起止两个时点的服务计数器确认实际运行了哪些服务。

```sh
bash scripts/with-test-fonts.sh python3 benchmarks/run.py \
  --out "$OUT/custom" --config examples/compact.toml \
  --rounds 3 --warmup 10 --seconds 300
cat "$OUT/custom/summary.md"
```

脚本默认记录当前工作区的 HEAD。测量未提交的改动时，请连同结果一起保存差异。需要排除工作区改动时，按下文步骤对照两个已提交的版本。

### 复现历史负载

下一段要求本地 Git 历史包含两个提交。脚本只将构建所需的文件解包到空目录，先构建两个版本再采样。两次测试共用当前工作区的基准脚本、测试数据、虚拟输入设备和主机动态库。只测当前提交时，将第一行改为 `REVISIONS="HEAD"`。此方式只读取已提交的源码。要测未提交的改动，请按照[基准指南](../../benchmarks/README.md)保存 release 可执行文件，另行记录改动。

开始前停止无关构建和性能分析工具。包括 Waybar 时，每个提交的空闲与稳定性采样约需 93 分钟，另计准备和交互时间。测试开发环境不提供 Waybar。若 `PATH` 中没有它，结果会在 `skipped` 下说明。需要纳入时，在两次空闲测试中用 `--waybar` 指定同一个可执行文件。

```sh
REVISIONS="aebf27d ae32acd"
(
  set -euo pipefail
  for ref in $REVISIONS; do
    dir="$OUT/$ref"
    mkdir -p "$dir/source"
    rev=$(git rev-parse --verify "$ref^{commit}")
    printf '%s\n' "$rev" > "$dir/revision"
    git archive "$rev" Cargo.toml Cargo.lock src crates examples fixtures example.toml |
      tar -xf - -C "$dir/source"
    cargo build --locked --release --manifest-path "$dir/source/Cargo.toml" \
      --target-dir "$dir/target" --bin ses --example cache-pressure
  done
  for ref in $REVISIONS; do
    dir="$OUT/$ref"
    bin="$dir/target/release/ses"
    rev=$(cat "$dir/revision")
    for i in 1 2 3; do
      bash scripts/with-test-fonts.sh "$dir/target/release/examples/cache-pressure" \
        > "$dir/cache-$i.txt"
    done
    bash scripts/with-test-fonts.sh python3 benchmarks/latency.py \
      --binary "$bin" > "$dir/latency.json"
    bash scripts/with-test-fonts.sh python3 benchmarks/run.py \
      --binary "$bin" --revision "$rev" --out "$dir/interactive" \
      --cases pointer panels desktop sliders --rounds 3 --warmup 4
    bash scripts/with-test-fonts.sh python3 benchmarks/run.py \
      --binary "$bin" --revision "$rev" --out "$dir/idle" \
      --cases clock minimal full daily waybar --seconds 300 --rounds 3 --warmup 10
    bash scripts/with-test-fonts.sh python3 benchmarks/run.py \
      --binary "$bin" --revision "$rev" --out "$dir/stable" \
      --cases daily --seconds 900 --rounds 1 --warmup 10
  done
)
```

测完历史版本后，按场景比较对应的结果目录。测其他提交时换成上面生成的目录名。只测一个版本时，直接查看各目录中的 `summary.md`、`results.json` 和空闲采样 CSV。Nix 闭包大小需单独测量，在采样时段以外分别检出两个版本，运行 `nix build` 和 `nix path-info -S ./result`。

```sh
for case_dir in idle interactive; do
  python3 benchmarks/compare.py "$OUT/aebf27d/$case_dir" "$OUT/ae32acd/$case_dir"
done
```

[对比脚本](../../benchmarks/compare.py)会拒绝轮次缺失、重复或记录中的主机信息、负载、脚本哈希、显式字体覆盖不一致的结果。仍需人工核对工具链、链接库、测试服务脚本和后台负载。保留异常轮次，在新目录重跑。报告应同时列出改善和回退、取值范围、两个提交号和跳过项。分享前删去本机路径、设备标识和日志。

## 定位差异

- **空闲开销** — 固定启用模块、订阅和服务状态。时钟按分钟更新，正在播放的媒体视图、持续订阅和真实服务的状态变化都可能产生更多事件。可以从 `clock` 开始，每次只增加一项功能。
- **内存** — 在面板开关次数相同时，对照 PSS、渲染缓存字节数、缓冲区槽位、共享内存、线程和文件描述符。即使订阅恢复原值，首次映射字体、中文字体回退、更多字形和仍在使用的图片也会增加内存。若每轮都持续增长，应延长测试时间。
- **显示和延迟** — 多屏、更高分辨率及分数缩放会增加缓冲区像素数。显卡驱动和合成器会影响缓冲区释放时机及事件传递。本次软件渲染无法估算 GPU 开销。要判断交互流畅度和续航，应在目标设备上复测。
