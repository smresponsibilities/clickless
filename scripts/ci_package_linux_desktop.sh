#!/usr/bin/env bash
# Reuse the private evdev fixture from release CI; never capture host input.
set -euo pipefail
bin="$(realpath "$1")"
evidence="$(realpath "$2")"
sudo apt-get update
sudo apt-get install -y xdotool x11-utils imagemagick openbox xcompmgr dbus-x11 python3-pil libgl1-mesa-dri mesa-vulkan-drivers xfce4-panel libglib2.0-bin python3-evdev acl xvfb xauth libasound2t64 libfontconfig1 libxkbcommon-x11-0 libxcb-shape0 libxcb-xfixes0 libxcb-render0 libxcb-randr0 libxcb-keysyms1 libegl1 libvulkan1
if [[ ! -c /dev/uinput ]]; then sudo modprobe uinput; fi
test -c /dev/uinput
fixture=$(mktemp -d)
mkdir -p "$evidence"
sudo -n /usr/bin/python3 -I scripts/ci_virtual_keyboard.py "$fixture" "$(id -un)" > "$evidence/virtual-keyboard.log" 2>&1 &
fixture_job=$!
cleanup() {
  if [[ -s "$fixture/pid" ]]; then
    sudo -n kill -TERM "$(cat "$fixture/pid")" 2>/dev/null || true
  fi
  wait "$fixture_job" || true
  rm -rf "$fixture"
}
trap cleanup EXIT
for _ in $(seq 1 60); do
  [[ -s "$fixture/device" ]] && break
  if ! kill -0 "$fixture_job" 2>/dev/null; then cat "$evidence/virtual-keyboard.log"; exit 1; fi
  sleep 0.5
done
if [[ ! -s "$fixture/device" ]]; then cat "$evidence/virtual-keyboard.log"; exit 1; fi
export CLICKLESS_INPUT_DEVICES="$(cat "$fixture/device")"
[[ "$CLICKLESS_INPUT_DEVICES" =~ ^/dev/input/event[0-9]+$ ]]
test -c "$CLICKLESS_INPUT_DEVICES" && test -r "$CLICKLESS_INPUT_DEVICES" && test -w "$CLICKLESS_INPUT_DEVICES"
export XDG_SESSION_TYPE=x11
export RUNNER_TEMP="$evidence"
bash scripts/with_ci_desktop.sh /usr/bin/python3 scripts/capture_unix_desktop.py --app clickless --bin-dir "$bin" --out "$evidence" --clickless-default-tray
