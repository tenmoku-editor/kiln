#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Summarize the five paired Linux release trials without crossing process boundaries."""
import json
from math import ceil
from pathlib import Path
from statistics import median
import sys


def read(label):
    return [json.loads(line) for line in (directory / (label + ".jsonl")).read_text().splitlines()]


def q(values, pct):
    return sorted(values)[ceil(len(values) * pct / 100) - 1]


def distribution(values):
    return "/".join(f"{q(values, p) / 1000:.3f}" for p in (50, 95, 99))


def latency(runs):
    # Compare the candidate's median trial p95 with this alert level, in ms.
    per_run = [q(values, 95) for values in runs]
    alert = max(max(per_run), 1.20 * median(per_run))
    flat = [v for values in runs for v in values]
    return distribution(flat), f"{min(per_run)/1000:.3f}–{max(per_run)/1000:.3f}", f"{alert/1000:.3f}"


def summary(runs):
    if sorted(r["repeat"] for r in runs) != [1, 2, 3, 4, 5]:
        raise ValueError("expected exactly five trials")
    paint, intervals, ticks, switches, memory, batch = [], [], [], [], [], []
    for r in runs:
        if len(r["samples"]) != 120 or r["idle_us"] < 29_990_000:
            raise ValueError("short trace")
        paint.append([s["render_to_paint_us"] for s in r["samples"]])
        stamps = [s["paint_us"] for s in r["samples"]]
        intervals.extend(y-x for x, y in zip(stamps, stamps[1:]))
        batch.extend(s["largest_row_batch"] for s in r["samples"])
        a, b = r["idle_start"], r["idle_end"]
        ticks.append(b["cpu_ticks"] - a["cpu_ticks"])
        switches.append(b["voluntary_context_switches"] - a["voluntary_context_switches"])
        memory.extend(t["peak_rss_kib"] for t in [a, b, r["end"]])
    first = [r["first_paint_us"] for r in runs]
    return [
        f"{median(first)/1000:.1f}", *latency(paint), distribution(intervals),
        str(sum(v > 1.5 * median(intervals) for v in intervals)),
        f"{max(memory)/1024:.1f}", str(max(batch)),
        str(sum(r["idle_content_paints"] for r in runs)),
        str(median(ticks)), str(median(switches))
    ]


if __name__ == "__main__":
    directory = Path(sys.argv[1])
    for workload in ("window", "list", "canvas"):
        meta, *rows = read(workload)
        if (meta["profile"] != "release" or meta["ticks_per_second"] != 100
                or len(rows) != 10 or any(r["workload"] != workload for r in rows)):
            raise ValueError(workload)
        for launch in ("gpui", "kiln"):
            results = summary([r for r in rows if r["launch"] == launch])
            print("| " + " | ".join([workload, launch, *results]) + " |")
    keys = [r["samples_us"] for r in read("converter")]
    if len(keys) != 5 or any(len(trial) != 30 for trial in keys):
        raise ValueError("expected five trials of 30 keys")
    print("\nConverter (ms), p50/p95/p99, trial p95 range and alert", *latency(keys))
