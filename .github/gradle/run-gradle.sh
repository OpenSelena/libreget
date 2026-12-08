#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
INIT_SRC="${SCRIPT_DIR}/maven-mirror.init.gradle"
INIT_DIR="${GRADLE_USER_HOME:-$HOME/.gradle}/init.d"

if [ -f "$INIT_SRC" ]; then
  mkdir -p "$INIT_DIR"
  cp "$INIT_SRC" "${INIT_DIR}/maven-mirror.init.gradle"
fi

max_attempts=3
delay=15

for attempt in $(seq 1 "$max_attempts"); do
  if "$@"; then
    exit 0
  else
    status=$?
  fi
  if [ "$attempt" -eq "$max_attempts" ]; then
    exit "$status"
  fi
  echo "WARN: command failed on attempt ${attempt}/${max_attempts} (exit ${status}); retrying in ${delay}s..." >&2
  sleep "$delay"
  delay=$((delay * 2))
done
