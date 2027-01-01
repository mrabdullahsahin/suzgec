#!/usr/bin/env bash
# Komutu sanal ekran, oturum veri yolu ve sessiz ses aygıtıyla çalıştırır.
set -euo pipefail
if [ -z "${SUZGEC_HEADLESS:-}" ]; then
  export SUZGEC_HEADLESS=1
  exec dbus-run-session -- xvfb-run -a -s "-screen 0 1400x900x24" "$0" "$@"
fi
XDG_RUNTIME_DIR=$(mktemp -d)
export XDG_RUNTIME_DIR WEBKIT_DISABLE_DMABUF_RENDERER=1
chmod 700 "$XDG_RUNTIME_DIR"
pulseaudio --daemonize=no --exit-idle-time=-1 -n -L module-null-sink -L module-native-protocol-unix --log-level=error >/dev/null 2>&1 &
trap 'kill %1 2>/dev/null || true' EXIT
sleep 1
"$@"
