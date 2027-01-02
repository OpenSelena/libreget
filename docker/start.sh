#!/usr/bin/env bash
# Keep the Tauri window on an internal display. Only HTTP is published.
set -euo pipefail
umask 077
mkdir -p "$XDG_RUNTIME_DIR" "$HOME/.config" "$HOME/Downloads" /tmp/.X11-unix
if [[ $# -eq 0 ]]; then
    exec dbus-run-session -- "$0" start
fi
if [[ ! -w "$HOME/Downloads" ]]; then
    echo "The downloads mount must be writable by UID $(id -u)." >&2
    exit 1
fi
printf 'XDG_DOWNLOAD_DIR="$HOME/Downloads"\n' > "$HOME/.config/user-dirs.dirs"
Xvfb "$DISPLAY" -nolisten tcp -screen 0 1280x820x24 &
python3 -B -u /opt/libreget/server.py &
for i in {1..120}; do
    if [[ -S "$XDG_RUNTIME_DIR/libreget.sock" ]] && xdpyinfo >/dev/null 2>&1; then break; fi
    sleep .1
done
test -S "$XDG_RUNTIME_DIR/libreget.sock"
xdpyinfo >/dev/null
cd "$HOME/Downloads"
libreget &
app=$!
trap 'kill -TERM "$app" 2>/dev/null || true' TERM INT
# The container needs all three processes. A disconnected relay cannot recover
# independently, so exit when any of them terminates.
wait -n
