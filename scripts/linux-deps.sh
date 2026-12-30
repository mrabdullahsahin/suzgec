#!/usr/bin/env bash
# Tauri derlemesi ve başsız testler için Ubuntu paketleri. `build` verilirse yalnızca derleme paketleri kurulur.
set -euo pipefail
pkgs=(libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libssl-dev libxdo-dev patchelf file)
if [ "${1:-}" != build ]; then
  pkgs+=(webkit2gtk-driver xvfb dbus-x11 pulseaudio gstreamer1.0-plugins-good gstreamer1.0-plugins-bad gstreamer1.0-libav gstreamer1.0-pulseaudio)
fi
sudo apt-get update
sudo NEEDRESTART_SUSPEND=1 apt-get install -y "${pkgs[@]}"
