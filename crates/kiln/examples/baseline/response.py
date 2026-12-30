#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Measure the converter result after synthetic direction changes on a private Xvfb."""
import argparse
import ctypes as c
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time


class ImageHeader(c.Structure):
    # Prefix of Xlib's XImage. The backing pixels remain owned by Xlib.
    _fields_ = [("width", c.c_int), ("height", c.c_int), ("xoffset", c.c_int),
                ("format", c.c_int), ("data", c.c_void_p), ("byte_order", c.c_int),
                ("bitmap_unit", c.c_int), ("bitmap_bit_order", c.c_int),
                ("bitmap_pad", c.c_int), ("depth", c.c_int), ("stride", c.c_int)]


def run(executable, directory, *, stdout=subprocess.DEVNULL, gaps_ms=None):
    env = dict(os.environ, XDG_CONFIG_HOME=directory, XDG_STATE_HOME=directory)
    with subprocess.Popen([executable], env=env, stdout=stdout) as app:
        try:
            windows = subprocess.check_output([
                "xdotool", "search", "--sync", "--onlyvisible", "--pid", str(app.pid)
            ], timeout=20)
            window = int(windows.splitlines()[0])
            subprocess.run(["xdotool", "windowfocus", str(window), "mousemove", "0", "0"],
                           check=True)
            time.sleep(1)
            return measure(window, gaps_ms)
        finally:
            app.terminate()


def measure(window, gaps_ms=None):
    x = c.CDLL("libX11.so.6")
    xt = c.CDLL("libXtst.so.6")
    x.XOpenDisplay.restype = c.c_void_p
    display = c.c_void_p(x.XOpenDisplay(None))
    if not display.value:
        raise RuntimeError("Start a private Xvfb display first")
    x.XGetImage.restype = c.POINTER(ImageHeader)
    x.XStringToKeysym.restype = c.c_ulong
    x.XKeysymToKeycode.restype = c.c_ubyte

    def pixels():
        # Output only, below the field and the focus ring in a 420x290 window.
        image = x.XGetImage(display, c.c_ulong(window), 20, 202, 170, 30,
                            c.c_ulong(0xffffffff), 2)
        if not image:
            raise RuntimeError("Result region unavailable")
        try:
            return c.string_at(image.contents.data, image.contents.stride * image.contents.height)
        finally:
            x.XDestroyImage(image)

    def press(key):
        code = x.XKeysymToKeycode(display, c.c_ulong(x.XStringToKeysym(key)))
        if not code:
            raise RuntimeError("Unmapped key")
        start = time.perf_counter_ns()
        for down in (1, 0):
            xt.XTestFakeKeyEvent(display, code, down, c.c_ulong(0))
        x.XFlush(display)
        return start

    try:
        if x.XDefaultDepth(display, x.XDefaultScreen(display)) != 24:
            raise RuntimeError("Use 24-bit Xvfb")
        press(b"Tab")
        time.sleep(0.5)
        initial = pixels()
        press(b"Right")
        time.sleep(0.5)
        reverse = pixels()
        if initial == reverse:
            raise RuntimeError("No change in converter result, check focus and geometry")
        press(b"Left")
        time.sleep(0.5)
        samples = []
        for _ in range(15):
            for key, old, new in [(b"Right", initial, reverse), (b"Left", reverse, initial)]:
                if pixels() != old:
                    raise RuntimeError("Unexpected initial result")
                start = press(key)
                while pixels() != new:
                    if time.perf_counter_ns() - start > 3_000_000_000:
                        raise RuntimeError("Result did not update")
                    time.sleep(0.002)
                samples.append((time.perf_counter_ns() - start) // 1000)
                time.sleep(0.1 if gaps_ms is None else gaps_ms[len(samples) - 1] / 1000)
        return samples
    finally:
        x.XCloseDisplay(display)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    args = parser.parse_args()
    for trial in range(1, 6):
        with tempfile.TemporaryDirectory() as storage:
            print(json.dumps({"trial": trial, "samples_us": run(args.executable.resolve(), storage)}),
                  flush=True)
