#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0

"""Run paired direct GPUI and Kiln baseline traces on an existing display."""

import argparse
import json
import os
import platform
import subprocess
import sys
import tempfile
from pathlib import Path


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    parser.add_argument("--workload", choices=("window", "list", "canvas"),
                        help="run just one paired workload on this display")
    parser.add_argument("--first-repeat", type=int, default=1, help="one-based trial to start with when resuming")
    parser.add_argument("--repeats", type=int, default=5)
    parser.add_argument("--idle", type=int, default=30, help="settled idle seconds per run")
    parser.add_argument("--samples", type=int, default=120, help="recorded paints per run")
    parser.add_argument("--profile", required=True, help="Cargo profile used to build the binary")
    parser.add_argument("--revision", required=True, help="Kiln source revision")
    parser.add_argument("--display-label", required=True, help="backend, display mode and scale")
    args = parser.parse_args()
    if args.repeats < 1 or args.first_repeat < 1:
        parser.error("--repeats and first-repeat must be positive")
    if not 1 <= args.idle <= 120 or not 2 <= args.samples <= 600:
        parser.error("expected 1–120 idle seconds and 2–600 samples")

    ticks = os.sysconf("SC_CLK_TCK") if hasattr(os, "sysconf") else None
    print(json.dumps({
        "revision": args.revision,
        "profile": args.profile,
        "display": args.display_label,
        "platform": platform.platform(),
        "cpus": os.cpu_count(),
        "affinity": sorted(os.sched_getaffinity(0)) if hasattr(os, "sched_getaffinity") else None,
        "ticks_per_second": ticks,
        "idle_seconds": args.idle,
        "samples_per_run": args.samples,
    }), flush=True)

    workloads = [args.workload] if args.workload else ("window", "list", "canvas")
    for repeat in range(args.first_repeat - 1, args.first_repeat - 1 + args.repeats):
        launches = ("gpui", "kiln") if repeat % 2 == 0 else ("kiln", "gpui")
        for workload in workloads:
            for launch in launches:
                with tempfile.TemporaryDirectory(prefix="kiln-baseline-") as storage:
                    config = Path(storage) / "config"
                    state = Path(storage) / "state"
                    env = dict(os.environ, KILN_BASELINE_CONFIG_DIR=str(config),
                               KILN_BASELINE_STATE_DIR=str(state))
                    measured = subprocess.run(
                        [str(args.executable.resolve()), launch, workload,
                         str(args.idle), str(args.samples)],
                        check=False, capture_output=True, text=True, env=env,
                        timeout=args.idle + 90,
                    )
                    if measured.stderr:
                        sys.stderr.write(measured.stderr)
                    measured.check_returncode()
                    data = json.loads(measured.stdout)
                    if len(data["samples"]) != args.samples or data["first_paint_us"] is None:
                        raise RuntimeError(f"{launch} {workload}: incomplete paint trace")
                    if workload == "list":
                        largest = max(item["largest_row_batch"] for item in data["samples"])
                        if largest == 0 or largest >= 100_000:
                            raise RuntimeError(f"{launch}: expected bounded visible list rows")
                    data["repeat"] = repeat + 1
                    print(json.dumps(data), flush=True)


if __name__ == "__main__":
    main()
