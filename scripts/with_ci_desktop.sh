#!/usr/bin/env bash
set -euo pipefail
# Private X11 session with a real StatusNotifier host. Never touch the user's desktop.
if [[ "$(uname -s)" == Linux ]]; then
  export LIBGL_ALWAYS_SOFTWARE=1
  export GDK_BACKEND=x11
  export WINIT_UNIX_BACKEND=x11
  unset WAYLAND_DISPLAY
  session_dir="$(mktemp -d)"
  trap 'rm -rf "$session_dir"' EXIT
  export XDG_CONFIG_HOME="$session_dir/config"
  export XDG_DATA_HOME="$session_dir/data"
  export XDG_RUNTIME_DIR="$session_dir/runtime"
  mkdir -p "$XDG_CONFIG_HOME/xfce4/xfconf/xfce-perchannel-xml" "$XDG_DATA_HOME" "$XDG_RUNTIME_DIR"
  chmod 700 "$XDG_RUNTIME_DIR"
  panel_config="$XDG_CONFIG_HOME/xfce4/xfconf/xfce-perchannel-xml/xfce4-panel.xml"
  # Use the distribution-provided default panel, which includes the real systray plugin.
  cp /etc/xdg/xfce4/panel/default.xml "$panel_config"
  grep -q 'value="systray"' "$panel_config"
  export CLICKLESS_DESKTOP_LOG_DIR="${RUNNER_TEMP:-$session_dir}/clickless-desktop-session"
  mkdir -p "$CLICKLESS_DESKTOP_LOG_DIR"
  xvfb-run -a -s '-screen 0 1600x1000x24 +extension GLX +render -noreset' dbus-run-session -- bash -euc '
    openbox >"$CLICKLESS_DESKTOP_LOG_DIR/openbox.log" 2>&1 &
    wm=$!
    xcompmgr >"$CLICKLESS_DESKTOP_LOG_DIR/compositor.log" 2>&1 &
    compositor=$!
    xfce4-panel --disable-wm-check >"$CLICKLESS_DESKTOP_LOG_DIR/panel.log" 2>&1 &
    panel=$!
    trap "kill $panel $compositor $wm 2>/dev/null || true" EXIT
    if ! gdbus wait --session --timeout 25 org.kde.StatusNotifierWatcher; then
      cat "$CLICKLESS_DESKTOP_LOG_DIR/panel.log" >&2
      echo "Desktop fixture failed: real StatusNotifierWatcher did not register." >&2
      exit 1
    fi
    kill -0 "$panel"
    "$@"
  ' bash "$@"
else
  exec "$@"
fi
