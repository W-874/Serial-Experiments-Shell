"""Linux process measurements shared by SES and the existing desktop service.

No cmdline, environment, window, audio client names, file paths or bus messages
are recorded. Use the kernel process CPU clock, including departed threads.
"""
import csv
import ctypes
import datetime
import json
import os
from pathlib import Path
import statistics
import time

NS = 1_000_000_000
_clock = ctypes.CDLL(None).clock_getcpuclockid
_clock.argtypes = [ctypes.c_int, ctypes.POINTER(ctypes.c_int)]
_clock.restype = ctypes.c_int


def stamp():
    return datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds")


def field(file, key):
    return int(next(line for line in file.read_text().splitlines()
                    if line.startswith(key + ":")).split()[1])


def process_cpu(pid):
    clock_id = ctypes.c_int()
    error = _clock(pid, ctypes.byref(clock_id))
    if error:
        raise OSError(error, os.strerror(error))
    return time.clock_gettime_ns(clock_id.value)


class Counter:
    def __init__(self, processes, cpu_ns, single_process=False):
        self.processes = processes
        self.cpu_ns = cpu_ns
        self.single = single_process
        self.last = {}
        self.totals = [0, 0]

    @classmethod
    def ses(cls, pid):
        return cls(lambda: [pid], lambda: process_cpu(pid), single_process=True)

    def sample(self):
        now = time.monotonic_ns()
        cpu = self.cpu_ns()
        counts = {}
        pss = rss = hwm = fds = threads = processes = 0
        for pid in self.processes():
            proc = Path("/proc") / str(pid)
            try:
                rollup = (proc / "smaps_rollup").read_text().splitlines()
                mem = {line.split(":")[0]: int(line.split()[1]) for line in rollup
                       if line.startswith(("Rss:", "Pss:"))}
                high = field(proc / "status", "VmHWM")
                files = len(list((proc / "fd").iterdir()))
                tasks = list((proc / "task").iterdir())
            except (FileNotFoundError, ProcessLookupError):
                if self.single:
                    raise
                continue
            processes += 1
            pss += mem["Pss"]
            rss += mem["Rss"]
            hwm += high
            fds += files
            threads += len(tasks)
            for task in tasks:
                try:
                    if self.single and (task / "children").read_text().strip():
                        raise RuntimeError("SES child observed, tree aggregation required")
                    status = (task / "status").read_text().splitlines()
                    current = tuple(int(line.split()[1]) for line in status
                                    if line.startswith(("voluntary_ctxt_switches:",
                                                        "nonvoluntary_ctxt_switches:")))
                except (FileNotFoundError, ProcessLookupError):
                    continue
                if len(current) != 2:
                    raise RuntimeError("missing context counters")
                previous = self.last.get(task.name, (0, 0))
                for index in range(2):
                    self.totals[index] += max(0, current[index] - previous[index])
                counts[task.name] = current
        self.last = counts
        if not pss or processes == 0:
            raise RuntimeError("empty sample")
        return dict(monotonicNs=now, bootNs=time.clock_gettime_ns(time.CLOCK_BOOTTIME),
                    pssKiB=pss, rssKiB=rss, hwmKiB=hwm, cpuNs=cpu,
                    voluntary=self.totals[0], involuntary=self.totals[1],
                    fds=fds, threads=threads, processes=processes)


def collect(counter, seconds, path, tick=None):
    rows = []
    with path.open("x") as stream:
        for n in range(seconds + 1):
            if rows:
                at = rows[0]["monotonicNs"] + n * NS
                time.sleep(max(0, (at - time.monotonic_ns()) / NS))
            if tick:
                tick(n)
            row = counter.sample()
            if not rows:
                writer = csv.DictWriter(stream, fieldnames=row.keys(), lineterminator="\n")
                writer.writeheader()
            writer.writerow(row)
            stream.flush()
            rows.append(row)
    return rows


def summarize(rows, duration, *, phase1=False):
    elapsed = rows[-1]["monotonicNs"] - rows[0]["monotonicNs"]
    if len(rows) != duration + 1 or elapsed < duration * NS:
        raise ValueError("incomplete measurement")
    # Only the original f44dc07 single-thread sampler lacks CLOCK_BOOTTIME.
    if not phase1:
        span = rows[-1]["bootNs"] - rows[0]["bootNs"]
        if abs(span - elapsed) > NS:
            raise ValueError("suspended measurement")
    result = dict(elapsedNs=elapsed)
    peak = 0
    for a, b in zip(rows, rows[1:]):
        delta = b["monotonicNs"] - a["monotonicNs"]
        if delta <= 0 or delta > 2 * NS or min(a["pssKiB"], b["pssKiB"]) <= 0:
            raise ValueError("sampling gap or missing memory")
        if any(a[k] > b[k] for k in ("cpuNs", "voluntary", "involuntary")):
            raise ValueError("counter reset")
        peak = max(peak, 100 * (b["cpuNs"] - a["cpuNs"]) / delta)
    for key in ("cpuNs", "voluntary", "involuntary"):
        result[key] = rows[-1][key] - rows[0][key]
    for key in ("pssKiB", "rssKiB", "hwmKiB", "fds", "threads", "processes"):
        values = [r[key] for r in rows]
        result[key] = dict(mean=round(statistics.mean(values), 3), min=min(values), max=max(values))
    result["cpuPct"] = round(100 * result["cpuNs"] / elapsed, 6)
    result["peakCpuPct"] = round(peak, 6)
    return result


def record(folder, data):
    temp = folder / "run.partial"
    temp.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n")
    temp.replace(folder / "run.json")
