#!/usr/bin/env bash
# Tauri derlemesi ve başsız testler için Ubuntu paketleri.
set -euo pipefail
sudo apt-get update
sudo apt-get install -y libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libssl-dev libxdo-dev patchelf file \
  webkit2gtk-driver xvfb dbus-x11 pulseaudio gstreamer1.0-plugins-good gstreamer1.0-plugins-bad gstreamer1.0-libav gstreamer1.0-pulseaudio
