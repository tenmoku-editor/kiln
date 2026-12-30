#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
set -euo pipefail
binary=$(realpath "${1:?Field Observations executable}")
if [[ ${2:-1} == matrix ]]; then
    for scale in 1 1.5 2; do
        bash "$0" "$binary" "$scale"
    done
    exit
fi
if [[ -z ${KILN_DATA_TEST_X11:-} ]]; then
    exec xvfb-run -a -s '-screen 0 2320x1740x24 -dpi 96' \
        env KILN_DATA_TEST_X11=1 bash "$0" "$binary" "${2:-1}"
fi
case "$2" in
    1|1.5|2) export GPUI_X11_SCALE_FACTOR="$2" ;;
    *) echo "Expected a scale of 1, 1.5, 2 or matrix" >&2; exit 2 ;;
esac
pixels() { awk -v scale="$2" -v value="$1" 'BEGIN { print scale * value }'; }

save=$(mktemp -d "${TMPDIR:-/tmp}/kiln-data.XXXXXX")
echo "Field Observations captures in $save"
export XDG_CONFIG_HOME="$save/config" XDG_STATE_HOME="$save/state" XDG_DATA_HOME="$save/data"
export VK_DRIVER_FILES="${VK_DRIVER_FILES:-/usr/share/vulkan/icd.d/lvp_icd.json}"
export KILN_DATA_TRACE=1
unset WAYLAND_DISPLAY
"$binary" >"$save/trace.jsonl" 2>"$save/app.log" &
pid=$!
trap 'kill "$pid" 2>/dev/null || true' EXIT
id=$(timeout 15 xdotool search --sync --onlyvisible --pid "$pid" --name '^Field Observations$' | head -1)
xdotool windowfocus "$id" windowmove "$id" 0 0 mousemove 2300 1700
sleep 1

capture() {
    ffmpeg -v error -y -f x11grab -draw_mouse 0 -window_id "$id" -i "$DISPLAY" \
        -frames:v 1 "$save/$1.png"
}

eval "$(xdotool getwindowgeometry --shell "$id" | grep -E '^(WIDTH|HEIGHT)=')"
[[ $WIDTH == "$(pixels 880 "$2")" && $HEIGHT == "$(pixels 600 "$2")" ]]
capture initial
resize() {
    xdotool windowsize --sync "$id" "$(pixels "$1" "$GPUI_X11_SCALE_FACTOR")" "$(pixels "$2" "$GPUI_X11_SCALE_FACTOR")"
    sleep .4
}
resize 1080 820
capture tall
resize 760 480
capture short
resize 880 600
xdotool key --delay 90 End Home End Home End
sleep .3
capture end
xdotool key Return Right equal
sleep .3
capture map
xdotool key Escape Up
xdotool key --delay 100 r Escape
sleep 1.2
xdotool key r
sleep 1.2
capture refreshed
xdotool key Tab shift+Tab Up
sleep .3
capture focus
xdotool mousemove "$(pixels 640 "$2")" "$(pixels 300 "$2")" mousedown 1 mousemove "$(pixels 676 "$2")" "$(pixels 324 "$2")" mouseup 1 click 4
sleep .3
capture pointer
xdotool mousemove "$(pixels 170 "$2")" "$(pixels 300 "$2")" click 1 key Up
sleep .3

python3 - "$save/trace.jsonl" "$2" <<'PY'
import json
import sys

with open(sys.argv[1]) as file:
    trace = [json.loads(line) for line in file if line.startswith("{")]
batches = [record for record in trace if "rows" in record]
assert batches and max(batch["count"] for batch in batches) <= 32, batches
assert any(batch["rows"][1] == 100_000 for batch in batches), batches
peak_live = max(record.get("peak_live_handlers", 0) for record in trace)
assert max(batch["count"] for batch in batches) <= peak_live <= 64, peak_live
events = [record for record in trace if "event" in record]
sizes = [b["count"] for b in batches if b["rows"][0] == 0 and b["count"] > 1]
assert min(sizes) <= 13 and max(sizes) >= 23 and sizes[-1] in (16, 17), sizes
selected = [r["selected"] for r in events if r["event"] == "select"]
assert selected[-2] < 99997 and selected[-1] == selected[-2] - 1, selected
assert selected[:-2] == [99999, 0, 99999, 0, 99999, 99998, 99997], events
assert [r["event"] for r in events if r["event"].startswith("focus_")] == [
    "focus_map", "focus_list", "focus_map", "focus_list", "focus_map"
], events
transforms = [record for record in events if record["event"] == "transform"]
assert transforms[1]["pan"] == [24.0, 0.0] and transforms[1]["zoom"] == 1.25, events
assert all(abs(a - b) < 0.1 for a, b in zip(transforms[-1]["pan"], [60.0, 24.0])) and transforms[-1]["zoom"] > 1.25, transforms
refresh = [record for record in events if record["event"].startswith("refresh_")]
assert [record["event"] for record in refresh] == [
    "refresh_started", "refresh_cancelled", "refresh_started", "refresh_committed"
], refresh
assert refresh[1]["patched_rows"] == refresh[2]["patched_rows"] == 0, refresh
assert refresh[3]["patched_rows"] == 128 and refresh[3]["revision"] == 1, refresh
assert refresh[3]["reading"] == refresh[0]["reading"] + 1, refresh
print(json.dumps({"records": 100_000, "scale": float(sys.argv[2]), "top_batches": sizes, "peak_live_handlers": peak_live, "max_row_batch": max(batch["count"] for batch in batches),
                  "events": events}, indent=2))
PY
