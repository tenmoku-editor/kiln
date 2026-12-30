#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
set -euo pipefail
binary=$(realpath "${1:?Comparison executable}")
if [[ $# == 1 ]]; then
    for mode in document map; do
        xvfb-run -a -s '-screen 0 1200x800x24 -dpi 96' bash "$0" "$binary" "$mode"
    done
    exit
fi
save=$(mktemp -d "${TMPDIR:-/tmp}/kiln-compare.XXXXXX")
echo "$2 captures in $save"
export XDG_CONFIG_HOME="$save/config" XDG_STATE_HOME="$save/state" XDG_DATA_HOME="$save/data"
export VK_DRIVER_FILES="${VK_DRIVER_FILES:-/usr/share/vulkan/icd.d/lvp_icd.json}"
export KILN_COMPARE_TRACE=1 GPUI_X11_SCALE_FACTOR=1
unset WAYLAND_DISPLAY
"$binary" "--$2" >"$save/events" 2>"$save/app.log" &
pid=$!
trap 'kill "$pid" 2>/dev/null || true' EXIT
id=$(timeout 15 xdotool search --sync --onlyvisible --pid "$pid" --name '^Comparison$' | head -1)
xdotool windowfocus "$id" windowmove "$id" 0 0 mousemove 1100 700
sleep 1
capture() {
    sleep .4
    ffmpeg -v error -f x11grab -draw_mouse 0 -window_id "$id" -i "$DISPLAY" -frames:v 1 "$save/$1.png"
}
xdotool key Down Tab l
capture unlinked
xdotool mousemove 750 330 click 5
capture moved
xdotool key l shift+Tab Up
capture linked
if [[ $2 == map ]]; then
    xdotool key Right
fi
sleep .3
python3 - "$save" "$2" <<'PY'
import pathlib, subprocess, sys
folder = pathlib.Path(sys.argv[1])
def pos(n):
    return f"Cell(0, {n})" if sys.argv[2] == "map" else f"Section({n})"
expected = [f"pane={side} linked={linked} [{pos(a)}, {pos(b)}]"
            for side,linked,a,b in [(0,"true",1,1),(1,"false",1,1),(1,"false",1,2),
                                    (1,"true",2,2),(0,"true",1,1)]]
if sys.argv[2] == "map":
    expected.append("pane=0 linked=true [Cell(1, 1), Cell(1, 1)]")
events = [line for line in (folder/"events").read_text().splitlines() if line.startswith("pane=")]
assert events == expected, events
def pixels(name,x):
    return subprocess.check_output(["ffmpeg","-v","error","-i",str(folder/(name+".png")),
        "-vf",f"crop=440:350:{x}:200","-pix_fmt","rgb24","-f","rawvideo","-"])
assert pixels("unlinked",30) == pixels("moved",30)
assert pixels("unlinked",530) != pixels("moved",530)
assert pixels("linked",530) == pixels("unlinked",530)
print(*events,sep="\n")
PY
