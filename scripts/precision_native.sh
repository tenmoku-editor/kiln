#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
set -euo pipefail
binary=$(realpath "${1:?precision example executable}")
mode=${2:-drawing}
case "$mode" in
    drawing) title="Precision Entry" ;;
    temperature) title="Temperature Setpoint" ;;
    *) echo "Unknown precision example: $mode" >&2; exit 2 ;;
esac
if [[ -z ${KILN_PRECISION_TEST_X11:-} ]]; then
    exec xvfb-run -a -s '-screen 0 800x600x24 -dpi 96' \
        env KILN_PRECISION_TEST_X11=1 bash "$0" "$binary" "$mode"
fi
save=$(mktemp -d "${TMPDIR:-/tmp}/kiln-precision.XXXXXX")
echo "Precision captures in $save"
export XDG_CONFIG_HOME="$save/config" XDG_STATE_HOME="$save/state" XDG_DATA_HOME="$save/data"
export VK_DRIVER_FILES="${VK_DRIVER_FILES:-/usr/share/vulkan/icd.d/lvp_icd.json}"
unset WAYLAND_DISPLAY
"$binary" >"$save/app.log" 2>&1 &
pid=$!
trap 'kill "$pid" 2>/dev/null || true' EXIT
id=$(timeout 15 xdotool search --sync --onlyvisible --pid "$pid" --name "^$title$" | head -1)
xdotool windowfocus "$id" windowmove "$id" 0 0 mousemove 750 520
sleep 2
capture() {
    sleep .25
    ffmpeg -v error -y -f x11grab -draw_mouse 0 -window_id "$id" -i "$DISPLAY" -frames:v 1 "$save/$1.png"
}
click() { xdotool mousemove "$1" "$2" click 1; }
if [[ $mode == temperature ]]; then
    capture initial
    xdotool key shift+Up
    capture stepped
    xdotool key Tab shift+Down
    capture tab_step
    click 471 110
    capture fahrenheit
    click 70 150
    xdotool key ctrl+a type -- '-4.00'
    xdotool key Return
    capture submitted
    xdotool key ctrl+a type -- '-14.00'
    xdotool key Return
    capture invalid
    xdotool key Escape
    capture escaped_invalid
    xdotool mousemove 250 191 mousedown 1 mousemove 310 191
    capture preview
    xdotool key Escape mouseup 1
    capture escaped_drag
    xdotool mousemove 250 191 mousedown 1 mousemove 310 191 mouseup 1
    capture released
    click 119 371
    capture undone
    xdotool mousemove 250 191 mousedown 1 mousemove 310 191 mousemove 700 520 mouseup 1
    capture released_outside
    click 55 371
    capture reset
    python3 - "$save" <<'TEMP'
from pathlib import Path
import subprocess
import sys

root = Path(sys.argv[1])

def fill(name):
    # Count the horizontal accent fill in the gauge area. The first fill
    # pixel supplies the theme color and the fixed crop excludes the labels.
    image = subprocess.check_output([
        "ffmpeg", "-v", "error", "-i", str(root / (name + ".png")),
        "-vf", "crop=440:1:40:300:exact=1", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"
    ])
    assert len(image) == 440 * 3
    return sum(image[i:i + 3] == image[:3] for i in range(0, len(image), 3))

widths = {name: fill(name) for name in [
    "initial", "stepped", "tab_step", "fahrenheit", "submitted", "invalid",
    "escaped_invalid", "preview", "escaped_drag", "released", "undone",
    "released_outside", "reset",
]}
print(widths)
# The gauge spans –25 to 40 °C. –4 °F is –20 °C.
for name, ticks in (("initial", 200), ("stepped", 210), ("submitted", -200), ("preview", -170)):
    assert abs(widths[name] - (440 * (ticks + 250) / 650)) <= 1, name
assert widths["initial"] == widths["tab_step"] == widths["fahrenheit"] == widths["reset"]
assert widths["submitted"] == widths["invalid"] == widths["escaped_invalid"]
assert widths["preview"] == widths["released"]
assert widths["submitted"] == widths["escaped_drag"] == widths["undone"] == widths["released_outside"]
TEMP
    exit
fi

capture initial
xdotool key shift+Up
capture stepped
xdotool key Up Up Up Up Up
capture fine_steps
xdotool key Tab shift+Down
capture tab_step
click 55 371
capture reset
click 470 110
capture centimetres
click 70 150
xdotool key ctrl+a type 2.00
xdotool key Return
capture submitted
xdotool key ctrl+a type 9.00
xdotool key Return
capture invalid
xdotool key Escape
capture escaped_invalid
xdotool mousemove 250 191 mousedown 1 mousemove 310 191
capture preview
xdotool key Escape mouseup 1
capture escaped_drag
xdotool mousemove 250 191 mousedown 1 mousemove 310 191 mouseup 1
capture released
click 119 371
capture undone
xdotool mousemove 250 191 mousedown 1 mousemove 310 191 mousemove 700 520 mouseup 1
capture released_outside
python3 - "$save" <<'PY'
from pathlib import Path
import subprocess
import sys
root = Path(sys.argv[1])

def stroke(name):
    image = subprocess.check_output([
        "ffmpeg", "-v", "error", "-i", str(root / (name + ".png")),
        "-vf", "crop=2:82:250:256", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"
    ])
    return sum(image[i] < 120 for i in range(0, len(image), 6))

widths = {name: stroke(name) for name in [
    "initial", "stepped", "fine_steps", "tab_step", "reset", "centimetres", "submitted", "invalid",
    "escaped_invalid", "preview", "escaped_drag", "released", "undone",
    "released_outside",
]}
print(widths)
assert widths["initial"] == 9
assert widths["stepped"] == 11
assert widths["fine_steps"] == 12
assert widths["tab_step"] == 10
assert widths["reset"] == widths["initial"] == widths["centimetres"]
assert widths["submitted"] == widths["invalid"] == widths["escaped_invalid"] == 40
assert widths["preview"] == widths["released"] == 46
assert widths["escaped_drag"] == widths["undone"] == widths["released_outside"] == 40
PY
