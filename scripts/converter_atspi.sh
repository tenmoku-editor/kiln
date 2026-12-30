#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Activate accessibility only on a private session bus.
set -euo pipefail
binary=$(realpath "${1:?Converter executable}")
out=$(mktemp -d "${TMPDIR:-/tmp}/kiln-atspi.XXXXXX")
export XDG_CONFIG_HOME="$out/config" XDG_STATE_HOME="$out/state" XDG_RUNTIME_DIR="$out"
export VK_DRIVER_FILES="${VK_DRIVER_FILES:-/usr/share/vulkan/icd.d/lvp_icd.json}"
unset WAYLAND_DISPLAY WAYLAND_SOCKET AT_SPI_BUS_ADDRESS
dbus-run-session -- xvfb-run -a -s '-screen 0 800x600x24 -dpi 96' bash -eu -c '
    gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus \
        --method org.freedesktop.DBus.Properties.Set org.a11y.Status IsEnabled "<true>" >/dev/null
    "$1" >"$XDG_RUNTIME_DIR/app.log" 2>&1 &
    app=$!
    trap "kill $app 2>/dev/null || true" EXIT
    id=$(timeout 15 xdotool search --sync --onlyvisible --pid "$app" --name "^Converter$" | head -1)
    xdotool windowfocus "$id"
    python3 "$2"
' bash "$binary" "$(dirname "$0")/converter_atspi.py"
