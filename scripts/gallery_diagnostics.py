# SPDX-License-Identifier: Apache-2.0
"""Paired Linux Gallery runs. Run under Xvfb with a path to the debug binary."""
import argparse
from contextlib import contextmanager
import ctypes as c
import hashlib
import json
import math
import os
import platform
from pathlib import Path
import subprocess
import sys
import tempfile
import time

x = c.CDLL("libX11.so.6")
x.XOpenDisplay.restype = c.c_void_p
display = c.c_void_p(x.XOpenDisplay(None))
if not display:
    raise SystemExit("An isolated X11 display is required")
x.XGetImage.restype = c.c_void_p
x.XGetPixel.restype = c.c_ulong
x.XResizeWindow.argtypes = [c.c_void_p, c.c_ulong, c.c_uint, c.c_uint]
x.XFlush.argtypes = [c.c_void_p]

WIDE = (1000, 660)
NARROW = (872, 620)
ANIMATION_FPS = 30
LAST_ANIMATION_FRAME = 180


def sample(window, position):
    # Read one pixel, without retaining window contents.
    image = c.c_void_p(x.XGetImage(display, c.c_ulong(window), *position, 1, 1, c.c_ulong(-1), 2))
    if not image:
        raise RuntimeError("X11 read failed")
    try:
        return x.XGetPixel(image, 0, 0)
    finally:
        x.XDestroyImage(image)


def stats(pid):
    fields = Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
    status = Path(f"/proc/{pid}/status").read_text()
    switches = dict(line.split(":", 1) for line in status.splitlines())
    try:
        cpu_ns, runnable_wait_ns, timeslices = map(
            int, Path(f"/proc/{pid}/schedstat").read_text().split()
        )
        if (cpu_ns, runnable_wait_ns, timeslices) == (0, 0, 0):
            cpu_ns = runnable_wait_ns = None
    except (OSError, ValueError):
        cpu_ns = runnable_wait_ns = None
    return dict(cpu_ticks=int(fields[11]) + int(fields[12]),
                main_voluntary_switches=int(switches["voluntary_ctxt_switches"]),
                main_involuntary_switches=int(switches["nonvoluntary_ctxt_switches"]),
                main_cpu_ns=cpu_ns, main_runnable_wait_ns=runnable_wait_ns)


def delta(before, after):
    values = {}
    for key, start in before.items():
        end = after[key]
        values[key] = end - start if start is not None and end is not None and end >= start else None
    return values


def key(keys):
    subprocess.run(["xdotool", "key", "--delay", "1", keys], check=True, timeout=2)


def theme_changes(window):
    position = (645, 45)
    timings = []
    pixel = sample(window, position)
    for _ in range(24):
        began = time.monotonic_ns()
        key("ctrl+shift+t")
        while (changed := sample(window, position)) == pixel:
            if time.monotonic_ns() - began > 2_000_000_000:
                raise RuntimeError("Theme did not change")
            time.sleep(0.002)
        timings.append((time.monotonic_ns() - began) // 1000)
        pixel = changed
        time.sleep(0.025)
    return timings


def resize(window, dimensions):
    x.XResizeWindow(display, window, *dimensions)
    x.XFlush(display)


def calibrate_resize(window, position):
    expected = {}
    for dimensions in (WIDE, NARROW, WIDE, NARROW):
        resize(window, dimensions)
        time.sleep(0.35)
        pixel = sample(window, position)
        if expected.setdefault(dimensions, pixel) != pixel:
            raise RuntimeError("Resize probe pixel was unstable during calibration")
    if expected[WIDE] == expected[NARROW]:
        raise RuntimeError("Resize probe pixel did not distinguish the two window sizes")
    return expected


def resize_changes(window, position, pixels):
    timings = []
    for dimensions in (WIDE, NARROW) * 12:
        began = time.monotonic_ns()
        resize(window, dimensions)
        while sample(window, position) != pixels[dimensions]:
            if time.monotonic_ns() - began > 2_000_000_000:
                raise RuntimeError(f"Gallery did not redraw at {dimensions}")
            time.sleep(0.002)
        timings.append((time.monotonic_ns() - began) // 1000)
        time.sleep(0.025)
    return timings


def frame_index(pixel):
    index = (pixel >> 8) & 0xff
    if (pixel >> 16) & 0xff == 0xe5 and (pixel & 0xff) == (index * 97) % 256:
        return index
    return None


def animation_position(window):
    # Find the idle marker within the Gallery's strip, below the native
    # title and menu chrome. The run stays at the calibrated window size.
    column = [(20, y) for y in range(112, 212)]
    rows = [point for point in column if frame_index(sample(window, point)) == 0]
    if len(rows) != 12:
        raise RuntimeError(f"Expected a 12-pixel animation marker, found {len(rows)} pixels")
    return rows[len(rows) // 2]


def animation_changes(window, position):
    xtest = c.CDLL("libXtst.so.6")
    xtest.XTestFakeMotionEvent.argtypes = [c.c_void_p, c.c_int, c.c_int, c.c_int, c.c_ulong]
    xtest.XTestFakeButtonEvent.argtypes = [c.c_void_p, c.c_uint, c.c_int, c.c_ulong]
    timings = []
    began = time.monotonic_ns()
    xtest.XTestFakeMotionEvent(display, 0, *position, 0)
    xtest.XTestFakeButtonEvent(display, 1, 1, 0)
    xtest.XTestFakeButtonEvent(display, 1, 0, 0)
    x.XFlush(display)
    previous = 0
    polls = []
    while previous < LAST_ANIMATION_FRAME:
        current = frame_index(sample(window, position))
        elapsed = (time.monotonic_ns() - began) // 1000
        polls.append(elapsed)
        if elapsed > 12_000_000:
            raise RuntimeError("Animation did not reach its final frame")
        if current is None or not previous <= current <= LAST_ANIMATION_FRAME:
            raise RuntimeError("Unexpected animation marker state")
        if current != previous:
            timings.append((current, elapsed))
            previous = current
        time.sleep(0.002)
    if len(timings) < 2:
        raise RuntimeError("Animation completed without an observable intermediate frame")
    return timings, poll_intervals(polls)


def distribution(samples):
    if not samples:
        return None
    samples = sorted(samples)
    return {**{f"p{p}": round(samples[math.ceil(len(samples) * p / 100) - 1], 2)
               for p in (50, 95, 99)}, "max": round(samples[-1], 2)}


def poll_intervals(stamps):
    return distribution([after - before for before, after in zip(stamps, stamps[1:])])


def animation_stage_timing(indices):
    callbacks = indices["callbacks"]
    paint_us = indices["paint_us"]
    if not callbacks or sorted(callbacks, key=lambda sample: sample[1]) != callbacks:
        raise RuntimeError("Expected ordered animation callback timestamps")
    first_callback = {}
    for index, elapsed in callbacks:
        if index:
            first_callback.setdefault(index, elapsed)
    # Beyond the history limit we cannot pair a paint with its callback.
    retained_indices = [index for index in indices["advanced"] if index <= callbacks[-1][0]]
    if list(first_callback) != retained_indices or len(paint_us) != len(indices["painted"]):
        raise RuntimeError("Animation timestamps disagree with the index trace")
    before_paint = [elapsed - first_callback[index]
                    for index, elapsed in zip(indices["painted"], paint_us)
                    if index in first_callback]
    if any(elapsed < 0 for elapsed in before_paint):
        raise RuntimeError("Animation paint preceded its selected callback")
    return dict(callback_count=len(callbacks), discarded_callbacks=indices["discarded_callbacks"],
                first_callback_us=callbacks[0][1],
                callback_intervals_us=poll_intervals([elapsed for _, elapsed in callbacks]),
                callback_to_content_paint_us=distribution(before_paint))


def animation_attribution(timings, indices):
    expected = set(range(1, LAST_ANIMATION_FRAME + 1))
    visible = {index for index, _ in timings}
    advanced, painted = (indices[name] for name in ("advanced", "painted"))
    if any(series != sorted(set(series)) for series in (advanced, painted)):
        raise RuntimeError("Animation paint and advance indices must increase")
    advanced, painted = set(advanced), set(painted)
    if not visible <= painted <= advanced <= expected:
        raise RuntimeError("Animation indices disagree between callbacks, paint and X11")
    return {
        "missed_before_advance": sorted(expected - advanced),
        "missed_before_paint": sorted(advanced - painted),
        "missed_after_paint": sorted(painted - visible),
    }


def animation_pacing(timings):
    first_index, first_us = timings[0]
    gaps = [(index - previous, elapsed - before)
            for (previous, before), (index, elapsed) in zip(timings, timings[1:])]
    period_us = 1_000_000 / ANIMATION_FPS
    return {
        "visible_updates": len(timings),
        "missed_indices": LAST_ANIMATION_FRAME - len(timings),
        # Include indices missed before the driver observed any change.
        "longest_missed_run": max(first_index - 1, *(step - 1 for step, _ in gaps)),
        "interval_us": distribution([elapsed for _, elapsed in gaps]),
        "intervals_over_50_ms": sum(elapsed > 50_000 for _, elapsed in gaps),
        "adjacent_interval_error_us": distribution([
            abs(elapsed - period_us) for step, elapsed in gaps if step == 1
        ]),
        "phase_error_us": distribution([
            abs((elapsed - first_us) - (index - first_index) * period_us)
            for index, elapsed in timings[1:]
        ]),
    }


# The worker polls the read end of a pipe so it stops even if the
# driver is interrupted before it can clean up.
BUSY_WORKER = """import select
import sys

while not select.select([sys.stdin], [], [], 0)[0]:
    sum(range(10_000))
"""


@contextmanager
def contend(cpus):
    workers = []
    try:
        for cpu in cpus:
            workers.append(subprocess.Popen(
                ["taskset", "-c", str(cpu), sys.executable, "-c", BUSY_WORKER],
                stdin=subprocess.PIPE,
            ))
        if workers:
            time.sleep(0.2)
        yield workers
    finally:
        for worker in workers:
            worker.stdin.close()
        for worker in workers:
            try:
                worker.wait(timeout=2)
            except subprocess.TimeoutExpired:
                worker.kill()
                worker.wait()


def contention_ticks(workers):
    if any(worker.poll() is not None for worker in workers):
        raise RuntimeError("A contention worker exited during the sample")
    return [stats(worker.pid)["cpu_ticks"] for worker in workers]


def trial(binary, enabled, workload, load_cpus, cache_content):
    with tempfile.TemporaryDirectory() as root, tempfile.TemporaryFile() as log:
        env = dict(os.environ, KILN_GALLERY_THEME="dark", KILN_GALLERY_CONFIG_DIR=root)
        env.pop("KILN_GALLERY_DIAGNOSTICS", None)
        env.pop("KILN_GALLERY_ANIMATION_PROBE", None)
        if workload == "animation":
            env["KILN_GALLERY_ANIMATION_PROBE"] = "1"
            env["KILN_GALLERY_ANIMATION_CACHE"] = "1" if cache_content else "0"
        env.pop("WAYLAND_DISPLAY", None)
        if enabled:
            env["KILN_GALLERY_DIAGNOSTICS"] = "1"
        app = subprocess.Popen([binary], env=env, stderr=log, stdout=subprocess.DEVNULL)
        try:
            window = subprocess.check_output([
                "xdotool", "search", "--sync", "--onlyvisible", "--pid", str(app.pid),
                "--name", "Kiln Gallery"
            ], timeout=10, text=True).splitlines()[0]
            subprocess.run(["xdotool", "windowfocus", window, "windowmove", window, "0", "0",
                            "windowsize", window, "1000", "660", "mousemove", "1100", "700"],
                           check=True, timeout=3)
            time.sleep(0.6)
            key("ctrl+f")
            time.sleep(0.4)
            # Move focus off the search caret before taking the idle sample.
            key("Tab")
            time.sleep(0.3)
            if workload == "resize":
                # This pixel falls inside the selected Dark pill at the
                # narrow size and in the header background at the wide size.
                position = (680, 42)
                pixels = calibrate_resize(int(window), position)
            elif workload == "animation":
                position = animation_position(int(window))
            start = stats(app.pid)
            time.sleep(1)
            idle = stats(app.pid)
            with contend(load_cpus) as workers:
                load_before = contention_ticks(workers)
                active = stats(app.pid)
                if workload == "resize":
                    timings = resize_changes(int(window), position, pixels)
                elif workload == "animation":
                    timings, sampler_intervals = animation_changes(int(window), position)
                else:
                    timings = theme_changes(int(window))
                end = stats(app.pid)
                load_ticks = [after - before
                              for before, after in zip(load_before, contention_ticks(workers))]
                if any(ticks <= 0 for ticks in load_ticks):
                    raise RuntimeError("A contention worker did no measurable CPU work")
            key("ctrl+q")
            if app.wait(timeout=5):
                raise RuntimeError("Gallery failed to quit cleanly")
        finally:
            if app.poll() is None:
                app.kill()
                app.wait()
        log.seek(0)
        reports = [json.loads(line) for line in log if line.startswith(b"{") and
                   b'"gallery_diagnostics"' in line]
        if len(reports) != int(enabled):
            raise RuntimeError("Unexpected diagnostics count")
        if enabled:
            report = reports[0]
            if report["content_paints"] < len(timings):
                raise RuntimeError("Missing content paint callbacks")
            if workload == "resize" and report["viewport_change_paints"] < len(timings):
                raise RuntimeError("Missing resize paint callbacks")
            cadence = report["paint_cadence"]
            samples = sum((cadence[name] or {}).get("count", 0) for name in
                          ("same_viewport_us", "changed_viewport_us", "long_gap_us"))
            if samples != (report["paint_interval_us"] or {}).get("count", 0):
                raise RuntimeError("Cadence classes do not account for all retained intervals")
            if not 0 <= report["first_content_paint_us"] <= report["elapsed_us"]:
                raise RuntimeError("First Gallery paint is outside the measurement interval")
        if workload == "animation":
            visible = {"animation_visible_frames": [
                {"index": index, "elapsed_us": elapsed} for index, elapsed in timings
            ], "animation_pacing": animation_pacing(timings),
                       "x11_sample_intervals_us": sampler_intervals,
                       "cached_animation_content": cache_content}
            if enabled:
                visible["animation_attribution"] = animation_attribution(
                    timings, reports[0]["animation_indices"]
                )
                visible["animation_stage_timing"] = animation_stage_timing(
                    reports[0]["animation_indices"]
                )
        else:
            visible = {f"{workload}_visible_us": timings}
        return dict(enabled=enabled, idle=delta(start, idle), active=delta(active, end),
                    load_cpu_ticks=load_ticks, **visible, report=reports[0] if reports else None)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--workload", choices=("theme", "resize", "animation"), default="theme")
    parser.add_argument("--load-cpus", type=int, nargs="+", default=(),
                        help="pin one busy process to each listed CPU during animation")
    parser.add_argument("--compare-animation-cache", action="store_true",
                        help="pair cached and uncached animation under each recorder condition")
    parser.add_argument("--pairs", type=int, default=4, help="pairs per comparison")
    args = parser.parse_args()
    cpus = os.sched_getaffinity(0)
    if (args.load_cpus or args.compare_animation_cache) and args.workload != "animation":
        parser.error("CPU load and cache comparison require --workload animation")
    if args.pairs < 1:
        parser.error("--pairs must be positive")
    if not set(args.load_cpus).issubset(cpus) or len(set(args.load_cpus)) != len(args.load_cpus):
        parser.error("--load-cpus needs distinct CPUs in the driver's affinity mask")
    binary = args.binary.resolve()
    with binary.open("rb") as handle:
        digest = hashlib.file_digest(handle, "sha256").hexdigest()
    trials = []
    for pair in range(args.pairs):
        sides = (False, True) if pair % 2 == 0 else (True, False)
        if args.compare_animation_cache:
            for enabled in sides:
                for cached in sides:
                    trials.append(trial(binary, enabled, args.workload, args.load_cpus, cached))
        else:
            for enabled in sides:
                trials.append(trial(binary, enabled, args.workload, args.load_cpus, True))
    print(json.dumps(dict(binary_sha256=digest, ticks_per_second=os.sysconf("SC_CLK_TCK"),
                          workload=args.workload, kernel=platform.release(), cpus=sorted(cpus),
                          load_cpus=args.load_cpus,
                          trials=trials), indent=2))
