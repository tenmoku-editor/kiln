#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Use the first menu entry to toggle the theme and restore by command shortcut.
set -euo pipefail
binary=$(realpath "${1:?Gallery executable}")
if [[ ${2:-} != --x11 ]]; then
    exec xvfb-run -a -s '-screen 0 1440x960x24 -dpi 96' bash "$0" "$binary" --x11
fi
out=$(mktemp -d "${TMPDIR:-/tmp}/kiln-menu.XXXXXX")
echo "Gallery captures in $out"
export XDG_CONFIG_HOME="$out/config" XDG_STATE_HOME="$out/state" XDG_DATA_HOME="$out/data"
export VK_DRIVER_FILES="${VK_DRIVER_FILES:-/usr/share/vulkan/icd.d/lvp_icd.json}"
export GPUI_X11_SCALE_FACTOR=1
unset WAYLAND_DISPLAY WAYLAND_SOCKET KILN_GALLERY_THEME
"$binary" >"$out/app.log" 2>&1 &
pid=$!
trap 'kill "$pid" 2>/dev/null || true' EXIT
id=$(timeout 15 xdotool search --sync --onlyvisible --pid "$pid" --name "Kiln Gallery" | head -1)
xdotool windowfocus "$id" windowmove "$id" 0 0 windowsize "$id" 1100 760 mousemove 1300 900
sleep 2
xdotool windowfocus "$id"
capture() {
    sleep .5
    ffmpeg -v error -f x11grab -draw_mouse 0 -window_id "$id" -i "$DISPLAY" -frames:v 1 "$out/$1.png"
}
capture initial
# xdotool resolves F10 to Alt+F10 on this Xvfb keymap. Send the
# physical function key without synthesized modifiers through XTest.
python3 - <<'KEY'
import ctypes as c
x = c.CDLL("libX11.so.6")
xt = c.CDLL("libXtst.so.6")
x.XOpenDisplay.restype = c.c_void_p
x.XStringToKeysym.restype = c.c_ulong
x.XKeysymToKeycode.restype = c.c_ubyte
display = c.c_void_p(x.XOpenDisplay(None))
if not display:
    raise SystemExit("X display unavailable")
code = x.XKeysymToKeycode(display, c.c_ulong(x.XStringToKeysym(b"F10")))
if not code:
    raise SystemExit("F10 unavailable")
for down in (1, 0):
    if not xt.XTestFakeKeyEvent(display, code, down, c.c_ulong(0)):
        raise SystemExit("XTest key injection failed")
x.XSync(display, 0)
x.XCloseDisplay(display)
KEY
capture open
xdotool key Return
capture toggled
xdotool key ctrl+shift+t
capture restored
python3 - "$out" <<'PY'
from pathlib import Path
import subprocess, sys
def image(name):
    return subprocess.check_output(["ffmpeg","-v","error","-i",str(Path(sys.argv[1])/(name+".png")),
                                    "-pix_fmt","gray","-f","rawvideo","-"])
initial = image("initial")
assert len(initial) == 1100*760
for state in ("open","toggled","restored"):
    current = image(state)
    changed = sum(abs(a-b) > 20 for a,b in zip(initial,current))/len(initial)
    print(state,changed)
    if state == "open":
        assert .002 < changed < .25
    elif state == "toggled":
        assert changed > .75
    else:
        assert changed < .01
PY
