# 性能测量

[English](README.md) · [手册首页](../README.zh-CN.md) · [构建 SES](../development/README.zh-CN.md) · [测量工具](../../benchmarks/README.md)

在一次发布前测量中，单独显示时钟时空闲 PSS（按比例分摊的内存）中位数为 8,468 KiB，日用配置为 11,369 KiB。下表对比 v0.1.0 发布前的 [aebf27d](https://github.com/W-874/Serial-Experiments-Shell/commit/aebf27d72b77660fe69dd81cff1988ae8118662a) 和 [ae32acd](https://github.com/W-874/Serial-Experiments-Shell/commit/ae32acdd2d6cf4b63998d34855234a34916ad73d)，数据来自同一台机器。要了解当前版本，可以[测量本地构建](#测量本地构建)。

变化最明显的是在时钟内移动指针。原来已经可以跳过重绘，复用已有布局后，4,092 次移动又省去了 4,092 次界面构建。跨控件仍会改变悬停状态，拖动保留起始目标，点击和滚动重新核对状态。每个交互表面需要保留点击区域。中英文混排的缓存测试耗时中位数增加了 10.9%。

## 测量环境与负载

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

测量工具未能隔离出功能相当的 DMS 服务组。`ae32acd` 的 `minimal` 第三轮曾出现 3.63 秒的采样间隔，超过 2 秒上限。该次记录单独保留，重新测量整轮后才计入下表。

## 如何读表

预热十秒后，[采样器](../../benchmarks/metrics.py)每秒读取一次 procfs，持续五分钟，含首尾共 301 次。表中取三轮中位数。每轮内存按平均值计算，单位 KiB。PSS 后的括号给出三个平均值的范围。

| 指标 | 含义 |
| --- | --- |
| PSS | `smaps_rollup` 中按比例分摊的驻留内存。多个进程映射同一共享页时，每个进程只计入相应份额。启动使用相同动态库的其他程序也可能改变 PSS。 |
| RSS | 进程映射的全部驻留内存。将多个进程的 RSS 相加可能重复计算共享页。 |
| 私有 | `Private_Clean` 与 `Private_Dirty` 之和，有助于区分私有分配和共享页。 |
| CPU | 进程 CPU 时钟包括采样期间已经退出的线程所消耗的时间。CPU 百分比等于 CPU 时间除以单调时钟经过的时间再乘 100，100% 对应一个逻辑核心。采样器和同进程测试服务的 CPU 耗时单列。空闲时几毫秒的差异不足以得出结论。 |
| 线程、FD | 从 `/proc` 读取的任务数和打开的文件描述符数。关注面板打开和关闭后的变化，以及反复开关后是否持续增长。 |
| 自愿与抢占切换 | 观测到的各线程上下文切换之和，包括等待输入和被调度器抢占。 |

## 空闲时的开销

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

### 从事件到重绘

`dispatches` 从事件循环次数中减去一次空闲查询，包含有效工作，无法据此推断耗电或无效唤醒。`frameBuilds` 统计界面帧，一帧可能包含多次 `sceneBuilds`。缓冲区复用会让栅格化次数（`draws`）与有变化的提交次数（`frames`）不同。`damagePixels` 统计整个提交矩形，也包含未改变的像素。

下表依次列出首帧时间（毫秒）、缓存和共享内存映射（字节）、订阅及连接数。`cacheBytes` 和 `shmBytes` 与驻留内存有重叠，加到 PSS 或 RSS 上会重复计算。

| 场景 | 版本 | 首帧 ms | 界面构建 | 场景构建次数 | 绘制 | 提交 | 重绘像素 | 缓存 | 共享内存 | 订阅 | 连接 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| clock | aebf27d | 3.206 | 5 | 5 | 5 | 5 | 8320 | 1758 | 284160 | 0 | 0 |
| minimal | aebf27d | 14.487 | 6 | 6 | 5 | 5 | 8320 | 3902 | 284160 | 2 | 1 |
| full | aebf27d | 18.474 | 5 | 5 | 5 | 5 | 8320 | 6234 | 284160 | 6 | 2 |
| daily | aebf27d | 3.796 | 5 | 10 | 5 | 5 | 8320 | 6483 | 284224 | 7 | 2 |
| clock | ae32acd | 4.005 | 5 | 5 | 5 | 5 | 8320 | 1674 | 284160 | 0 | 0 |
| minimal | ae32acd | 3.755 | 5 | 5 | 5 | 5 | 8320 | 3902 | 284160 | 2 | 1 |
| full | ae32acd | 3.938 | 5 | 5 | 5 | 5 | 8320 | 6238 | 284160 | 6 | 2 |
| daily | ae32acd | 4.712 | 5 | 5 | 5 | 5 | 8320 | 6234 | 284224 | 7 | 2 |

## 交互开销

每版测三轮，每轮预热四秒。CPU 时间包括 IPC 和结尾等待稳定的 80 毫秒，括号内是范围。事件合并可能改变实际工作量，对比时也要看完成的操作和实际送达的指针事件。辅助提交包含捕获面板外部点击的表面。

- **Mock** — `pointer` 的两种移动模式各向 Sway 发送 4,092 个请求，每次收到确认后等待 500 微秒。`same` 在提示出现后留在时钟区域，`sweep` 横扫顶栏。`sliders` 用虚拟指针拖动音量和亮度滑块。
- **原生后端** — `panels` 依次开关信息中心、音频和控制中心面板，各 21 次。`desktop` 包括通知替换、隔离剪贴板、启动器中文搜索、NetworkManager、BlueZ 和 MPRIS 突发事件、调色板重载及 1.25 倍缩放的第二块屏幕。输入中文搜索词未覆盖输入法预编辑和提交过程。

| 场景 | 版本 | CPU ms | 移动 | 界面构建 | 场景构建次数 | 绘制 | 提交 | 辅助 | 重绘像素 |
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

按中位数、最近秩 P95、最大值排列。JSON 中以 `Us` 结尾的值均已从微秒换算为毫秒。每个面板首次打开 3 次、重复 60 次，计时到面板获得键盘焦点为止，包含轮询耗时。启动记录首个进程和同会话 4 次重启，保留系统页缓存。Mock 启动分别列出进程内首帧和外部观测耗时。指针指标记录了 100 次从收到 Mock 指针移动回调到提交重绘区域（damage）的耗时，不含设备传输、合成显示和屏幕扫描。保留全部样本。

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

## 资源占用随时间的变化

- 同控件内的 CPU 耗时为 465.05 → 279.49 毫秒。`ae32acd` 的 Daily 先核对实际提交的前台缓冲区，再决定是否构建壁纸场景。缩放重置、失效和图片替换仍会重绘。其他全局更新仍可能重建无关顶栏。单一损伤矩形可能包含未改变的像素。缺少 viewporter 时，捕获面板外点击仍需全逻辑尺寸的透明缓冲区。更复杂的区域调度需要更大负载的证据。
- 中英文混合压力测试以 1.25 倍渲染 3,000 个不同标签及一个重复标签。三轮耗时中位数为 131548 → 145847 微秒，中位数增加 10.9%，两组范围重叠。渲染 2,048 条后，观测到的最少掩膜数从 61 增至 1,536。保留此方案是为了限制内存并避免清空全部缓存。像素和均为 16,061,778,849。`ae32acd` 中，标签、字形掩膜和启动器图标在达到上限时分批淘汰近期少用的条目。负载上限分别为 1 MiB、4 MiB 和 512 KiB。代价是维护访问记录。哈希表、字体映射、活跃图片和整形引擎内部资源另计。旧策略在达到 2,048 个条目后清空全部掩膜。
- 面板第 1、6、21 轮关闭后，PSS 中位数为 14138 → 14998 → 15024 KiB，共享内存映射 284224 → 284224 → 284224 字节，文件描述符 34 → 34 → 34，线程 4 → 4 → 4。关闭后图层、订阅和匹配规则数量均恢复。另一次 Daily 连续空闲 900 秒，PSS 为 11389–11457 KiB，线程 4，文件描述符 34，其中 15 次提交包含重绘区域。更长期的实际设备会话仍需验证。
- Cargo release 二进制大小为 11285744 → 11309864 字节。使用锁定的 flake 单独测得 Nix 运行时闭包为 144559816 → 144588288 字节。

## 测量本地构建

在能够访问 procfs 的 Linux 上检出源码。第一行进入[测试环境](../development/README.zh-CN.md)，其余命令在同一个 Bash 会话的仓库根目录执行。每次运行使用新目录。下面的短测用来检查环境，可能一次时钟更新也碰不到。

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

### 测一份顶栏配置

下面的命令使用 [compact.toml](../../examples/compact.toml) 测三轮空闲开销，每轮五分钟。可以换成自己信任且显示顶栏的配置。工具会把文件复制到临时目录，图片要写绝对路径。隔离的服务仍提供模拟读数。可在 `results.json` 中对照首尾服务计数。默认记录 HEAD，测量未提交的改动时另存差异。

```sh
bash scripts/with-test-fonts.sh python3 benchmarks/run.py \
  --out "$OUT/custom" --config examples/compact.toml \
  --rounds 3 --warmup 10 --seconds 300
cat "$OUT/custom/summary.md"
```

### 复现两版对比

下面的 Bash 脚本从本地历史提取两版构建输入，先完成两次构建再采样。测量工具、输入席位、测试数据和主机库保持一致。只测当前提交可以设 `REVISIONS="HEAD"`。未提交的改动可按[测量工具说明](../../benchmarks/README.md)使用单独保存的二进制文件。

算上 Waybar，每个版本的空闲和稳定性测量约需 93 分钟，准备和交互另计。先停下其他构建和性能分析。测试环境不含 Waybar，`PATH` 里找不到时会列入 `skipped`。要纳入对比，两次空闲测量都用 `--waybar` 指定同一个程序。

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

测其他版本时替换下面的目录名。单次运行的结果见 `summary.md`、`results.json` 和空闲 CSV。Nix 闭包大小单独测量，在采样以外的时间分别切换到对应版本，运行 `nix build` 和 `nix path-info -S ./result`。

```sh
for case_dir in idle interactive; do
  python3 benchmarks/compare.py "$OUT/aebf27d/$case_dir" "$OUT/ae32acd/$case_dir"
done
```

[对比脚本](../../benchmarks/compare.py)会拒绝轮次缺失、重复或记录中的主机信息、负载、脚本哈希、显式字体覆盖不一致的结果。仍需人工核对工具链、链接库、测试服务脚本和后台负载。保留异常轮次，在新目录重跑。报告应同时列出改善和回退、取值范围、两个提交号和跳过项。分享前删去本机路径、设备标识和日志。

## 定位变化

空闲 CPU 占用高时，从 `clock` 开始，每次多开一个功能。媒体播放、反复查询 IPC、重连和改写配置都会唤醒主循环。持续取值时优先用订阅。可以对比 `ses stats` 中的 `frames`、`wakeups`、`pointerMotions`、`reloads`、`rejected`、`services.reconnects` 和 `timers`。查询本身也会唤醒 SES。

如果 SES 正在运行，用 `systemctl --user show ses.service -p MainPID` 或 `ps -u "$(id -u)" -o pid,etime,rss,comm` 找到进程号。在 Bash 中把 `pid` 设为这个数字。具备 procfs 读取权限并安装 sysstat 后，每次操作面板后在相同的空闲时刻采样。

```sh
grep -E '^(Rss|Pss|Private_Clean|Private_Dirty):' "/proc/$pid/smaps_rollup"
pidstat -p "$pid" 1 10
```

- **内存** — 在面板开关次数相同时，对照 PSS、渲染缓存字节数、缓冲区槽位、共享内存、线程和文件描述符。即使订阅恢复原值，首次映射字体、中文字体回退、更多字形和仍在使用的图片也会增加内存。若每轮都持续增长，应延长测试时间。
- **显示和延迟** — 多屏、更高分辨率及分数缩放会增加缓冲区像素数。显卡驱动和合成器会影响缓冲区释放时机及事件传递。本次软件渲染无法估算 GPU 开销。要判断交互流畅度和续航，应在目标设备上复测。
