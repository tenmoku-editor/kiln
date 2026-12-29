# SPDX-License-Identifier: Apache-2.0
"""Paired Linux Gallery runs. Run under Xvfb with a path to the debug binary."""
import argparse
import ctypes as c
import hashlib
import json
import os
import platform
from pathlib import Path
import subprocess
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


def trial(binary, enabled, workload):
    with tempfile.TemporaryDirectory() as root, tempfile.TemporaryFile() as log:
        env = dict(os.environ, KILN_GALLERY_THEME="dark", KILN_GALLERY_CONFIG_DIR=root)
        env.pop("KILN_GALLERY_DIAGNOSTICS", None)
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
            start = stats(app.pid)
            time.sleep(1)
            idle = stats(app.pid)
            timings = (resize_changes(int(window), position, pixels) if workload == "resize"
                       else theme_changes(int(window)))
            end = stats(app.pid)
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
        return dict(enabled=enabled, idle=delta(start, idle), active=delta(idle, end),
                    **{f"{workload}_visible_us": timings},
                    report=reports[0] if reports else None)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--workload", choices=("theme", "resize"), default="theme")
    args = parser.parse_args()
    binary = args.binary.resolve()
    with binary.open("rb") as handle:
        digest = hashlib.file_digest(handle, "sha256").hexdigest()
    trials = [trial(binary, side, args.workload) for pair in range(4) for side in
              ((False, True) if pair % 2 == 0 else (True, False))]
    print(json.dumps(dict(binary_sha256=digest, ticks_per_second=os.sysconf("SC_CLK_TCK"),
                          workload=args.workload, kernel=platform.release(), cpus=sorted(os.sched_getaffinity(0)),
                          trials=trials), indent=2))
