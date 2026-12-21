"""Validate complete DESIGN §09 runs independently and print their Markdown tables."""
import argparse
import csv
import datetime as dt
import json
from pathlib import Path
from statistics import mean, median

NAMES = {
    "empty": "空 Bar",
    "full": "完整 Bar",
    "niri": "niri 事件流",
    "playing": "信息中心播放",
    "paused": "信息中心暂停",
    "closed": "关闭后",
    "single": "加屏前",
    "dual": "增加第二屏",
    "unplugged": "拔屏后",
}
SECOND = 1_000_000_000


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def records(path):
    return [json.loads(line) for line in path.read_text().splitlines()]


def span(rows, key):
    values = [p[key] for p in rows]
    low, high = min(values), max(values)
    return str(low) if low == high else f"{low}–{high}"


def validate_run(r, points, duration):
    key = (r["round"], r["case"])
    require(len(points) == duration + 1, f"{key} sample count")
    peak = 0
    for a, b in zip(points, points[1:]):
        delta = b["monotonicNs"] - a["monotonicNs"]
        if "bootNs" in a:
            require(0 < delta <= 2 * SECOND and abs((b["bootNs"] - a["bootNs"]) - delta) < SECOND,
                    f"{key} sampling gap or suspended")
        require(delta > 0 and all(b[k] >= a[k] for k in ("cpuNs", "voluntary", "involuntary")),
                f"{key} counters must be monotonic")
        peak = max(peak, 100 * (b["cpuNs"] - a["cpuNs"]) / delta)
    elapsed = points[-1]["monotonicNs"] - points[0]["monotonicNs"]
    require(elapsed >= duration * SECOND, f"{key} incomplete sample window")
    memory = [p["pssKiB"] for p in points]
    require(min(memory) > 0, f"{key} PSS")
    first, last = r["initial"], r["final"]
    required = dict(elapsedNs=elapsed, pssMeanKiB=round(mean(memory), 2),
                    pssPeakKiB=max(memory), peakCpuPct=round(peak, 6),
                    dispatches=last["wakeups"] - first["wakeups"] - 1)
    for k in ("cpuNs", "voluntary", "involuntary"):
        required[k] = points[-1][k] - points[0][k]
    required["cpuPct"] = round(100 * required["cpuNs"] / elapsed, 6)
    for k in ("frames", "damagePixels", "auxiliary"):
        required[k] = last[k] - first[k]
    for k, value in required.items():
        require(value >= 0 and r[k] == value, f"{key} invalid {k}")
    case = r["case"]
    require(first["reloads"] == last["reloads"], f"{key} config changed")
    for state in (first, last):
        require(state["panel"] == ("clock" if case in ("playing", "paused") else None)
                and state["keyboardFocus"] == (case in ("playing", "paused"))
                and state["playing"] == (case == "playing")
                and state["timers"]["progress"] == (case == "playing")
                and state["timers"]["minute"] == (case != "empty")
                and state["niri"] == state["niriListening"] == (case == "niri")
                and not state["rejected"], f"{key} unexpected scenario state")
        require(all(o["bar"]["height"] == 26 and o["bar"]["y"] == 0
                    and o["bar"]["width"] == o["width"]
                    and o["surfaces"] == (3 if case in ("playing", "paused") else 1)
                    for o in state["outputs"]), f"{key} unexpected live surfaces")
        if case == "niri":
            require(state["outputs"][0]["hasTitle"], f"{key} lost focused window")
        dimensions = sorted((o["width"], o["height"], o["bar"]["scale120"])
                            for o in state["outputs"])
        expected = [(1366, 768, 120)] + ([(1536, 864, 150)] if case == "dual" else [])
        require(dimensions == expected, f"{key} {dimensions}")
    return mean(memory)


def load(raw, startup, first_round=False):
    meta = json.loads((raw / "1-bar/meta.json").read_text())
    flags = meta["flags"]
    warm, duration, count, cycles = (int(flags[k]) for k in ("warmup", "duration", "rounds", "cycles"))
    require(warm >= 60 and duration >= 300 and count >= 3 and cycles >= 100,
            "DESIGN §09 needs 60 s warmup, 300 s measurement, 3 rounds and 100 cycles")
    if first_round:
        count = 1
    require(not meta["sourceChanges"], "benchmark source had local changes")
    runs, stress = [], []
    groups = {"bar": ["empty", "full", "niri"], "hub": ["playing", "paused", "closed"],
              "outputs": ["single", "dual", "unplugged"]}
    for n in range(1, count + 1):
        for name, cases in groups.items():
            folder = raw / f"{n}-{name}"
            batch = json.loads((folder / "meta.json").read_text())
            require(batch == dict(meta, round=n, batch=name, start=batch["start"]),
                    f"{folder} inconsistent metadata")
            group = records(folder / "runs.jsonl")
            require([(r["round"], r["case"]) for r in group] == [(n, k) for k in cases],
                    f"{folder} incomplete or unordered runs")
            samples = {(n, k): [] for k in cases}
            with (folder / "samples.csv").open(newline="") as stream:
                for row in csv.DictReader(stream):
                    key = int(row.pop("round")), row.pop("case")
                    samples[key].append({k: int(v) for k, v in row.items()})
            prev = dt.datetime.fromisoformat(batch["start"])
            for run in group:
                key = n, run["case"]
                start = dt.datetime.fromisoformat(run["start"])
                require((start - prev).total_seconds() >= warm - 1, f"{key} warmup")
                prev = start + dt.timedelta(seconds=run["elapsedNs"] / SECOND)
                run["pssKiB"] = validate_run(run, samples[key], duration)
                runs.append(run)
            if name == "outputs":
                stress.extend(records(folder / "cycles.jsonl"))
    require([(p["round"], p["cycle"]) for p in stress] == [
        (n, i) for n in range(1, count + 1) for i in range(cycles + 1)
    ], "incomplete open-close log")
    require(all(p["surfaces"] == p["timers"] == 1 and not p["progress"] and not p["niriListening"]
                for p in stress), "resources still active after close")
    starts = records(startup) + records(startup.with_name("startup-direct.jsonl"))
    pairs = len(starts) // 4
    require(pairs >= 10 and sorted((p["sample"], p["seat"], p["direct"]) for p in starts) == [
        (i, seat, direct) for i in range(1, pairs + 1)
        for seat in (False, True) for direct in (False, True)
    ] and all(p["firstFrameUs"] > 0 and p["binarySha256"] == meta["binarySha256"] for p in starts),
            "incomplete startup pairs")
    helpers = records(startup.with_name("font-cost.jsonl"))
    require(len(helpers) == pairs * len(meta["fonts"]) and all(
        p["rssSource"] == "GNU time %M"
        and min(p["cpuUs"], p["elapsedNs"], p["peakRssKiB"]) > 0 for p in helpers
    ), "incomplete font queries or unsupported RSS acquisition")
    for family, choice in meta["fonts"].items():
        trials = [r for r in helpers if r["family"] == family and r["file"] == choice["file"]]
        require([p["round"] for p in trials] == list(range(1, pairs + 1)),
                f"missing helper measurements for {family}")
    return meta, runs, stress, starts, helpers


def table(header, rows, *, last=False):
    def line(row):
        print("| " + " | ".join(map(str, row)) + " |")

    print()
    line(header)
    line(["---"] * len(header))
    for row in rows:
        require(len(row) == len(header), "table column count")
        line(row)
    if not last:
        print()


def report(meta, runs, cycles, starts, helpers):
    flags = meta["flags"]
    count, duration = len({r["round"] for r in runs}), int(flags["duration"])
    if meta.get("phase") == 2:
        print("# Phase 2 模拟后端与单独 niri 事件流\n")
        print("除 niri 外均显式使用 --mock。niri 只读场景的右栏为空，禁用设备需求，单独验证合成器事件流。"
              "原版 niri 右栏还有模拟设备，两者不能直接比较。真实全功能 Bar 另测。\n")
    else:
        print("# Phase 1 测量明细\n")
    if count < 3:
        print("**单轮记录**。采样已停止，未满足设计文档 §09 的三轮门槛。仅汇总第一轮完整窗口。\n")
    print(f'测量自 {meta["start"]} 开始。构建对应提交 `{meta["revision"][:12]}`。'
          f'每个场景先预热 {flags["warmup"]} 秒，再记录 {duration} 秒，共 {count} 轮。'
          f'下表根据 {len(runs) * (duration + 1)} 个采样点、{len(cycles)} 条开关记录'
          f'和 {len(starts)} 次启动生成。见[复现步骤与限制](../PERFORMANCE.md)。')
    print(f"\n## {count} 轮合计\n")
    print("PSS 取所有采样点的平均值及最大值。CPU 为单核占比，峰值取相邻采样点之间的最高值。"
          "计数列按轮相加。唤醒指应用事件循环返回，频率按该场景实际总时长计算。切换次数按自愿和非自愿分别列出。")
    summary = []
    for case, name in NAMES.items():
        group = [r for r in runs if r["case"] == case]
        def total(k):
            return sum(r[k] for r in group)
        summary.append([name, f'{mean(r["pssKiB"] for r in group) / 1024:.3f}',
                        f'{max(r["pssPeakKiB"] for r in group) / 1024:.3f}',
                        f'{total("cpuNs") / 1e6:.3f}', f'{100 * total("cpuNs") / total("elapsedNs"):.6f}',
                        f'{max(r["peakCpuPct"] for r in group):.6f}', total("dispatches"),
                        f'{total("dispatches") * SECOND / total("elapsedNs"):.4f}',
                        f'{total("voluntary")} / {total("involuntary")}', total("frames"),
                        total("damagePixels"), total("auxiliary")])
    table(["场景", "平均 MiB", "峰值 MiB", "CPU ms", "CPU %", "峰值 %", "唤醒", "唤醒/秒", "切换",
           "内容帧", "受损像素", "辅助层附着"], summary)
    print("## 多屏与面板增量\n")
    print("每组配对均取同一 Sway 会话内的平均 PSS 相减，单位为 KiB。最后一列为采样结束时两屏与单屏的共享内存池容量差，单位为字节。")
    paired = []
    def pool(r):
        return sum(o["shmBytes"] for o in r["final"]["outputs"])

    for n in range(1, count + 1):
        data = {r["case"]: r for r in runs if r["round"] == n}
        paired.append([
            data[a]["pssKiB"] - data[b]["pssKiB"]
            for a, b in [("full", "empty"), ("playing", "paused"), ("closed", "paused"),
                         ("dual", "single"), ("unplugged", "single")]
        ] + [pool(data["dual"]) - pool(data["single"])])
    if count > 1:
        paired.append([mean(column) for column in zip(*paired)])
    table(["轮次", "完整 − 空", "播放 − 暂停", "关闭 − 暂停", "双屏 − 加屏前", "拔屏 − 加屏前", "池容量差"],
          [[str(i) if i <= count else "平均", *(f"{v:+.2f}" for v in row)]
           for i, row in enumerate(paired, 1)])
    print("## 连续打开与关闭\n")
    print("每轮先记录关闭基线。每次打开均等待真实缓冲，再关闭并采样。内存与前后十次均值的单位均为 KiB。"
          "范围覆盖基线及每次关闭后的状态。")
    rows = []
    for n in range(1, count + 1):
        series = [p for p in cycles if p["round"] == n]
        rows.append([n, *(series[i]["pssKiB"] for i in (0, 1, 10, 50, -1)),
                     f'{mean(p["pssKiB"] for p in series[1:11]):.1f}',
                     f'{mean(p["pssKiB"] for p in series[-10:]):.1f}',
                     *(span(series, k) for k in ("fds", "glyphs", "slots", "shmBytes", "surfaces", "timers"))])
    table(["轮次", "基线", "第 1 次", "第 10 次", "第 50 次", f'第 {flags["cycles"]} 次',
           "前十均值", "后十均值", "FD", "字形", "槽位", "池字节", "表面", "定时器"], rows)
    print("## 启动\n")
    print("每次启动独立进程，从进入 Wayland 运行函数到首次提交有内容的缓冲。PSS 取启动约一秒之后的采样。")
    rows = []
    for direct in (False, True):
        for seat in (True, False):
            group = [s for s in starts if s["seat"] == seat and s["direct"] == direct]
            values = [s["firstFrameUs"] for s in group]
            rows.append(["文件路径" if direct else "字体族", "有" if seat else "无",
                         len(group), min(values), median(values), max(values),
                         median(s["pssKiB"] for s in group)])
    table(["字体声明", "虚拟输入设备", "次数", "最小 µs", "中位 µs", "最大 µs", "PSS 中位 KiB"], rows)
    print("## 字体查询进程\n")
    print("在相同类型的隔离会话中单独运行系统 fc-match。每对查询先测耗时和 CPU，再用 GNU time 的 %M "
          "单独测峰值 RSS。该值与 SES 的 PSS 不能相加。显式使用三个文件路径时无需这些查询。")
    rows = []
    for family in meta["fonts"]:
        group = [r for r in helpers if r["family"] == family]
        rows.append([family, len(group), f'{median(r["elapsedNs"] for r in group) / 1e6:.3f}',
                     f'{median(r["cpuUs"] for r in group) / 1000:.3f}',
                     median(r["peakRssKiB"] for r in group), max(r["peakRssKiB"] for r in group)])
    table(["字体族", "查询对数", "耗时中位 ms", "CPU 中位 ms", "峰值 RSS 中位 KiB", "峰值 RSS 最大 KiB"], rows)
    print("## 每轮采样\n")
    print("槽位、池容量和字形数取窗口末端。受损像素为提交给合成器的矩形面积之和。")
    table(["轮次", "场景", "秒", "平均 KiB", "峰值 KiB", "CPU ms", "CPU %", "峰值 %",
           "唤醒", "内容帧", "受损像素", "槽位", "池字节", "字形"],
          [[r["round"], NAMES[r["case"]], f'{r["elapsedNs"] / SECOND:.4f}', f'{r["pssKiB"]:.2f}',
            r["pssPeakKiB"], f'{r["cpuNs"] / 1e6:.3f}', f'{r["cpuPct"]:.6f}', f'{r["peakCpuPct"]:.6f}',
            r["dispatches"], r["frames"], r["damagePixels"],
            sum(o["slots"] for o in r["final"]["outputs"]), pool(r), r["final"]["glyphs"]] for r in runs],
          last=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--raw", type=Path, default=Path("docs/performance/raw"))
    parser.add_argument("--startup", type=Path, default=Path("docs/performance/startup.jsonl"))
    parser.add_argument("--first-round", action="store_true",
                        help="report only the first complete round as preliminary data")
    args = parser.parse_args()
    report(*load(args.raw, args.startup, args.first_round))
