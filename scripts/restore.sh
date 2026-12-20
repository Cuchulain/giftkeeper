#!/usr/bin/env bash
# Restore a GiftKeeper backup archive into the data volume.
#
#   scripts/restore.sh [--yes] <archive.tar.gz>
#
# Stops the container, runs `giftkeeper restore` in a one-off container of the same image
# (volume mounted read-write, archive read-only), then starts the container again.
# THE CURRENT DATABASE AND PHOTOS ARE REPLACED. Before that the script tries to write a
# safety backup of the current state into the volume at /data/backups/pre-restore-<ts>.tar.gz.
#
# Environment:
#   CONTAINER     container name                                   [giftkeeper]
#   COMPOSE_FILE  compose file used to stop/start the container    [<repo>/compose.yaml]
#                 (set to an empty string to use plain `docker stop/start`; for Portainer
#                 stacks use that or stop/start the stack in the Portainer UI)

set -euo pipefail

CONTAINER="${CONTAINER:-giftkeeper}"
script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
COMPOSE_FILE="${COMPOSE_FILE-${script_dir}/../compose.yaml}"

log() { printf '%s %s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$*"; }
die() { log "ERROR: $*" >&2; exit 1; }
usage() { awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "${BASH_SOURCE[0]}"; }

yes=0
archive=""
for arg in "$@"; do
  case "$arg" in
    --yes | -y) yes=1 ;;
    -h | --help) usage; exit 0 ;;
    -*) die "unknown option: $arg" ;;
    *) [ -z "$archive" ] || die "only one archive may be given"; archive="$arg" ;;
  esac
done
[ -n "$archive" ] || { usage >&2; exit 2; }
[ -f "$archive" ] || die "archive not found: $archive"
tar -tzf "$archive" >/dev/null 2>&1 || die "not a valid tar.gz archive: $archive"

command -v docker >/dev/null 2>&1 || die "docker not found"
docker inspect "$CONTAINER" >/dev/null 2>&1 || die "container '$CONTAINER' not found (set CONTAINER=...)"

image="$(docker inspect --format '{{.Image}}' "$CONTAINER")"
volume="$(docker inspect --format '{{range .Mounts}}{{if eq .Destination "/data"}}{{.Name}}{{end}}{{end}}' "$CONTAINER")"
[ -n "$volume" ] || die "container '$CONTAINER' has no named volume mounted at /data"

archive_dir="$(cd "$(dirname "$archive")" && pwd)"
archive_name="$(basename "$archive")"

log "container: $CONTAINER"
log "volume:    $volume"
log "archive:   $archive_dir/$archive_name"
if [ "$yes" -ne 1 ]; then
  printf 'This REPLACES all current GiftKeeper data in volume "%s". Type "yes" to continue: ' "$volume"
  read -r answer
  [ "$answer" = "yes" ] || die "aborted"
fi

compose_cmd() {
  if [ -n "$COMPOSE_FILE" ] && [ -f "$COMPOSE_FILE" ]; then
    docker compose -f "$COMPOSE_FILE" "$@"
  else
    return 1
  fi
}

log "stopping $CONTAINER"
compose_cmd stop >/dev/null 2>&1 || true
docker stop "$CONTAINER" >/dev/null 2>&1 || true
[ "$(docker inspect --format '{{.State.Running}}' "$CONTAINER")" = "false" ] || die "could not stop $CONTAINER"

run_oneoff() {
  docker run --rm --network none --read-only --tmpfs /tmp \
    --user 65532:65532 --cap-drop ALL --security-opt no-new-privileges:true \
    -v "${volume}:/data" -v "${archive_dir}:/restore:ro" \
    --entrypoint /app/giftkeeper "$image" "$@"
}

ts="$(date -u +%Y%m%dT%H%M%SZ)"
log "writing safety backup of the current state (best effort)"
if ! run_oneoff backup --output "/data/backups/pre-restore-${ts}.tar.gz" >/dev/null 2>&1; then
  log "WARNING: safety backup failed (empty or damaged volume?); continuing"
fi

log "restoring"
if ! run_oneoff restore "/restore/${archive_name}"; then
  log "restore FAILED; container stays stopped. Start it again with: docker start $CONTAINER"
  exit 1
fi

log "starting $CONTAINER"
compose_cmd start >/dev/null 2>&1 || true
docker start "$CONTAINER" >/dev/null 2>&1 || true
[ "$(docker inspect --format '{{.State.Running}}' "$CONTAINER")" = "true" ] || die "could not start $CONTAINER"
log "done; check the app (docker logs $CONTAINER)"
