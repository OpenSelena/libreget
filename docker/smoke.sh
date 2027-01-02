#!/usr/bin/env bash
# Usage: bash docker/smoke.sh <local-image> [host-port]
set -euo pipefail

image=${1:?Supply a locally built image}
port=${2:-17681}
container=$(docker create --pull=never --init --read-only \
  --cap-drop=ALL --security-opt=no-new-privileges --shm-size=512m \
  --tmpfs /tmp:rw,nosuid,nodev,size=1g,mode=1777 --volume /home/desktop \
  --env "LIBREGET_PORT=$port" --publish "127.0.0.1:$port:6080" "$image")
trap 'docker rm --force --volumes "$container" >/dev/null' EXIT
docker start "$container" >/dev/null

for _ in {1..90}; do
  health=$(docker inspect --format '{{if .State.Running}}{{.State.Health.Status}}{{else}}stopped{{end}}' "$container")
  [[ "$health" == starting ]] || break
  sleep 1
done
if [[ "$health" != healthy ]]; then
  docker logs --tail 60 "$container" >&2
  exit 1
fi

origin="http://127.0.0.1:$port"
curl --noproxy '*' --fail --silent --show-error --max-time 10 "$origin/" --output /dev/null
curl --noproxy '*' --fail --silent --show-error --max-time 10 "$origin/api/invoke" \
  -H "Origin: $origin" -H 'X-LIBREGET: 1' -H 'Content-Type: application/json' \
  --data '{"cmd":"get_settings","args":{}}' |
  python3 -c 'import json, sys
if not isinstance(json.load(sys.stdin)["result"]["download"], dict):
    sys.exit("Unexpected response from get_settings")'
curl --noproxy '*' --fail --silent --show-error --max-time 10 "$origin/api/events" \
  -H "Origin: $origin" -H 'X-LIBREGET: 1' -H 'Content-Type: application/json' \
  --data '{"boot":null,"cursor":null}' |
  python3 -c 'import json, sys
events = json.load(sys.stdin)["events"]
if not any(e["event"] == "queue-state-update" and e["payload"] == [] for e in events):
    sys.exit("Missing initial queue snapshot on fresh profile")'
echo 'LibreGet passed health, page, Tauri IPC and queue checks.'
