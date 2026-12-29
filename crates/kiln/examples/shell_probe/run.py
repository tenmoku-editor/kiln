#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Measure a fresh, empty Kiln window on Linux under a private X display."""

import argparse
import json
import os
import platform
import select
import subprocess
import tempfile
import time
from pathlib import Path


def snapshot(pid, root):
    proc = Path("/proc") / str(pid)
    status = dict(line.split(":", 1) for line in (proc / "status").read_text().splitlines())
    ticks = (proc / "stat").read_text().rsplit(")", 1)[1].split()
    watches = []
    fds = 0
    config = root / "config"
    config_inode = config.stat().st_ino if config.exists() else None
    for fd in (proc / "fd").iterdir():
        try:
            target = os.readlink(fd)
            if "inotify" in target:
                lines = (proc / "fdinfo" / fd.name).read_text().splitlines()
                watches.extend(int(line.split("ino:", 1)[1].split()[0], 16)
                               for line in lines if line.startswith("inotify wd:"))
            fds += 1
        except FileNotFoundError:
            # GPUI can close a transient file during enumeration.
            continue
    return {
        "cpu_ticks": sum(map(int, ticks[11:13])),
        "main_voluntary_switches": int(status["voluntary_ctxt_switches"]),
        "rss_kib": int(status["VmRSS"].split()[0]),
        "peak_kib": int(status["VmHWM"].split()[0]),
        "threads": int(status["Threads"]),
        "fds": fds,
        "inotify_marks": len(watches),
        "config_dir_watched": config_inode in watches,
        "layout_files": sum(p.is_file() for p in (root / "state").rglob("*")),
    }


def trial(args, mode, repeat):
    with tempfile.TemporaryDirectory(prefix="k0-shell-") as d:
        root = Path(d)
        config = root / "config"
        config.mkdir()
        env = dict(os.environ, KILN_SHELL_PROBE_CONFIG_DIR=str(config),
                   KILN_SHELL_PROBE_STATE_DIR=str(root / "state"))
        proc = subprocess.Popen([args.executable.resolve(), mode], stdout=subprocess.PIPE,
                                text=True, env=env)
        try:
            if not select.select([proc.stdout], [], [], 30)[0]:
                raise RuntimeError(f"{mode} never started")
            event = json.loads(proc.stdout.readline())
            assert event["mode"] == mode and event["workspace"] == (mode in ("workspace", "layout"))
            time.sleep(2)
            first = snapshot(proc.pid, root)
            start = time.monotonic()
            time.sleep(args.idle)
            elapsed = time.monotonic() - start
            last = snapshot(proc.pid, root)
            assert first["config_dir_watched"] == last["config_dir_watched"] == (mode != "no-watch"), (mode, first, last)
            assert (last["layout_files"] > 0) == (mode == "layout"), (mode, last)
            print(json.dumps(dict(event, repeat=repeat, idle_s=round(elapsed, 5),
                                  before=first, after=last)), flush=True)
        finally:
            proc.terminate()
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait()


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("executable", type=Path)
    p.add_argument("--idle", type=float, default=30)
    p.add_argument("--repeats", type=int, default=5)
    p.add_argument("--modes", nargs="+", choices=("root", "workspace", "no-watch", "layout"),
                   default=["root", "workspace"])
    p.add_argument("--profile", required=True)
    p.add_argument("--revision", required=True)
    args = p.parse_args()
    if args.repeats < 1 or not 0 < args.idle <= 120:
        p.error("need at least one repeat and a positive idle period up to 120 seconds")
    print(json.dumps(dict(profile=args.profile, revision=args.revision, platform=platform.platform(),
                          ticks_per_s=os.sysconf("SC_CLK_TCK"), affinity=sorted(os.sched_getaffinity(0)),
                          modes=args.modes, repeats=args.repeats, idle_s=args.idle)), flush=True)
    for n in range(args.repeats):
        for mode in (reversed(args.modes) if n % 2 else args.modes):
            trial(args, mode, n + 1)


if __name__ == "__main__":
    main()
