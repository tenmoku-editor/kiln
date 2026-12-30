#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Validate and summarize the alternating dedicated-worker trials."""
import json
from math import ceil
from pathlib import Path
from statistics import median
import sys


def percentile(values, p):
    return sorted(values)[ceil(len(values) * p / 100) - 1] / 1000


def summarize(path):
    meta, *rows = map(json.loads, path.read_text().splitlines())
    if not meta["affinity"] or len(rows) != 10:
        raise ValueError("Expected affinity and five paired trials")
    pair = tuple(meta.get("policies", ["busy", "paced"]))
    if pair not in (("busy", "paced"), ("paced", "responsive")):
        raise ValueError("Unexpected policy comparison")
    for i, row in enumerate(rows):
        expected = pair[0] if i % 4 in (0, 3) else pair[1]
        if row["policy"] != expected or row["trial"] != i // 2 + 1:
            raise ValueError("Unexpected trial order")
        if expected == "responsive" and row.get("acknowledged", 0) < 28:
            raise ValueError("Insufficient X11 redraw acknowledgements")
        gaps = row.get("gaps_ms", [100] * 30)
        if len(gaps) != 30 or gaps != rows[i ^ 1].get("gaps_ms", [100] * 30):
            raise ValueError("Input timings must match within each pair")
        if len(row["samples_us"]) != 30 or min(row["samples_us"]) <= 0:
            raise ValueError("Expected 30 successful result changes")
        if len(row["progress"]) != 2:
            raise ValueError("Expected two jobs")
        rates = []
        for points in row["progress"]:
            if len(points) < 6 or any(t >= u or a >= b for (t, a), (u, b) in zip(points, points[1:])):
                raise ValueError("Job stopped progressing")
            rates.append(1000 * (points[-1][1] - points[0][1]) / (points[-1][0] - points[0][0]))
        if round(sum(rates), 1) != row["chunks_per_second"]:
            raise ValueError("Throughput does not match observed progress")

    print(path.name, meta["affinity"])
    for policy in pair:
        runs = [r for r in rows if r["policy"] == policy]
        pooled = [sample for r in runs for sample in r["samples_us"]]
        percentiles = "/".join(f"{percentile(pooled, p):.3f}" for p in (50, 95, 99))
        trials = [percentile(r["samples_us"], 95) for r in runs]
        throughput = median(r["chunks_per_second"] for r in runs)
        print(f"{policy}: pooled ms {percentiles}, median p95 {median(trials):.3f} ms, "
              f"{throughput:.1f} chunks/s, trial p95s {trials}")


if __name__ == "__main__":
    for name in sys.argv[1:]:
        summarize(Path(name))
