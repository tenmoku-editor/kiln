# SPDX-License-Identifier: Apache-2.0
"""Check shell probe traces and print their startup, resource and idle summaries."""
import json
from pathlib import Path
from statistics import median
import sys


def span(values):
    lo, hi = min(values), max(values)
    return str(lo) if lo == hi else f"{lo}–{hi}"


def summarize(filename):
    with Path(filename).open(encoding="utf-8") as stream:
        meta = json.loads(next(stream))
        trials = [json.loads(line) for line in stream]
    assert len(trials) == len(meta["modes"]) * meta["repeats"]
    series = {}
    for mode in meta["modes"]:
        rows = [row for row in trials if row["mode"] == mode]
        assert [row["repeat"] for row in rows] == list(range(1, meta["repeats"] + 1))
        for row in rows:
            assert row["idle_s"] >= meta["idle_s"] * 0.99
            assert row["workspace"] == (mode in ("workspace", "layout"))
            for sample in (row["before"], row["after"]):
                assert sample["config_dir_watched"] == (mode != "no-watch")
                assert (sample["layout_files"] > 0) == (mode == "layout")
        series[mode] = [row["start_us"] for row in rows]
        rss = [row["after"]["rss_kib"] / 1024 for row in rows]
        cpu = [(row["after"]["cpu_ticks"] - row["before"]["cpu_ticks"])
               * 1000 / meta["ticks_per_s"] for row in rows]
        resources = [span([row["after"][key] for row in rows])
                     for key in ("threads", "fds", "inotify_marks", "layout_files")]
        print(f"| {mode} | {median(series[mode])/1000:.2f} | {median(rss):.1f} | "
              f"{median(cpu):.0f} | {' | '.join(resources)} |")
    if "root" in series and "workspace" in series:
        delta = [(ws - root) / 1000 for root, ws in
                 zip(series["root"], series["workspace"], strict=True)]
        print(f"Paired workspace minus root (ms) {delta}, median {median(delta):.3f}")


if __name__ == "__main__":
    for file in sys.argv[1:]:
        summarize(file)
