#!/usr/bin/env bash
set -euo pipefail
# Private X11 session, never interact with a real user's desktop.
if [[ "$(uname -s)" == Linux ]]; then
  export LIBGL_ALWAYS_SOFTWARE=1
  export GDK_BACKEND=x11
  export WINIT_UNIX_BACKEND=x11
  unset WAYLAND_DISPLAY
  exec xvfb-run -a -s '-screen 0 1600x1000x24 +extension GLX +render -noreset' dbus-run-session -- bash -euc '
    openbox >/tmp/diypets-ci-openbox.log 2>&1 &
    xcompmgr >/tmp/diypets-ci-compositor.log 2>&1 &
    sleep 2
    exec "$@"
  ' bash "$@"
else
  exec "$@"
fi
