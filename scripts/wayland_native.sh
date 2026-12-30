#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Drive a native Wayland client through a nested Weston compositor.
set -euo pipefail
binary=$(realpath "${1:?Field Observations executable}")
if [[ ${2:-} != --nested ]]; then
    exec xvfb-run -a -s '-screen 0 1280x880x24 -dpi 96' bash "$0" "$binary" --nested
fi
out=$(mktemp -d "${TMPDIR:-/tmp}/kiln-weston.XXXXXX")
echo "Wayland evidence in $out"
export XDG_RUNTIME_DIR="$out" XDG_CONFIG_HOME="$out/config" XDG_DATA_HOME="$out/data" XDG_STATE_HOME="$out/state"
export VK_DRIVER_FILES="${VK_DRIVER_FILES:-/usr/share/vulkan/icd.d/lvp_icd.json}"
unset WAYLAND_DISPLAY WAYLAND_SOCKET
app=
weston -B x11 --renderer=pixman --width=1200 --height=800 --socket=kiln-test \
    --idle-time=0 --no-config >"$out/weston.log" 2>&1 &
weston_pid=$!
trap 'if [[ -n ${app:-} ]]; then kill "$app" 2>/dev/null || true; fi; kill "$weston_pid" 2>/dev/null || true' EXIT
for _ in {1..100}; do
    [[ -S $out/kiln-test ]] && break
    sleep .1
done
[[ -S $out/kiln-test ]]
xdotool mousemove 600 400
env -u DISPLAY WAYLAND_DISPLAY=kiln-test WAYLAND_DEBUG=client KILN_DATA_TRACE=1 \
    "$binary" >"$out/events.jsonl" 2>"$out/client.log" &
app=$!
wait_for() {
    for _ in {1..100}; do
        grep -q "$1" "$out/events.jsonl" && return
        kill -0 "$app"
        sleep .1
    done
    tail "$out/events.jsonl" >&2
    exit 1
}
wait_for '"rows"'
sleep .6
xdotool key --delay 140 End Return Right Escape Up
wait_for '"selected":99998'
grep -Eq 'xdg_toplevel.*set_title\("Field Observations"' "$out/client.log"
grep -Eq 'wl_surface.*attach\(wl_buffer' "$out/client.log"
grep -Eq 'wl_keyboard.*\.key\(' "$out/client.log"
grep -Eq 'wl_surface.*commit\(' "$out/client.log"
python3 - "$out/events.jsonl" <<'PY'
import json, sys
with open(sys.argv[1]) as file:
    events = [json.loads(line) for line in file if '"event"' in line]
assert [e["event"] for e in events] == ["select","focus_map","transform","focus_list","select"], events
assert events[0]["selected"] == 99999 and events[-1]["selected"] == 99998, events
assert events[2]["pan"] == [24, 0], events
print(json.dumps(events, indent=2))
PY
