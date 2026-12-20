#!/usr/bin/env bash
# GiftKeeper host-side backup (run from cron on the Docker host).
#
# Creates a consistent archive inside the running container (SQLite VACUUM INTO + photos),
# copies it to the host, removes it from the data volume and keeps the newest $KEEP archives.
#
# Environment:
#   CONTAINER   container name                       [giftkeeper]
#   BACKUP_DIR  destination directory on the host    [./backups]
#   KEEP        number of archives kept on the host  [14]
#   CLEANUP_IMAGE  tiny image used to delete the archive from the data volume
#                  (the GiftKeeper image is distroless and has no shell)  [busybox:stable]
#
# Cron example (every night at 02:30, log to a file; use absolute paths):
#   30 2 * * * BACKUP_DIR=/srv/backups/giftkeeper /opt/giftkeeper/scripts/backup.sh >>/var/log/giftkeeper-backup.log 2>&1
#
# The archive contains ALL data including gift ideas hidden from the recipients.
# Store it like a password vault (the script creates it with mode 600).

set -euo pipefail

CONTAINER="${CONTAINER:-giftkeeper}"
BACKUP_DIR="${BACKUP_DIR:-./backups}"
KEEP="${KEEP:-14}"
CLEANUP_IMAGE="${CLEANUP_IMAGE:-busybox:stable}"

log() { printf '%s %s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$*"; }
die() { log "ERROR: $*" >&2; exit 1; }

command -v docker >/dev/null 2>&1 || die "docker not found"
case "$KEEP" in
  '' | *[!0-9]* | 0) die "KEEP must be a positive integer (got '$KEEP')" ;;
esac

state="$(docker inspect --format '{{.State.Running}}' "$CONTAINER" 2>/dev/null)" \
  || die "container '$CONTAINER' not found (set CONTAINER=...)"
[ "$state" = "true" ] || die "container '$CONTAINER' is not running"

umask 077
mkdir -p "$BACKUP_DIR"

ts="$(date -u +%Y%m%dT%H%M%SZ)"
name="giftkeeper-${ts}.tar.gz"
remote="/data/backups/${name}"
local_file="${BACKUP_DIR%/}/${name}"

log "creating backup in container $CONTAINER"
docker exec "$CONTAINER" /app/giftkeeper backup --output "$remote" >/dev/null \
  || die "backup command failed inside the container"

cleanup_remote() {
  # Remove the archive from the data volume so that it does not grow without bound.
  local volume
  volume="$(docker inspect --format '{{range .Mounts}}{{if eq .Destination "/data"}}{{.Name}}{{end}}{{end}}' "$CONTAINER")"
  if [ -n "$volume" ] \
    && docker run --rm --network none --read-only -v "${volume}:/data" --entrypoint rm \
      "$CLEANUP_IMAGE" -f "$remote" >/dev/null 2>&1; then
    return 0
  fi
  log "WARNING: could not delete $remote from the volume (is $CLEANUP_IMAGE available? is /data a named volume?). Delete it manually."
}

if ! docker cp "${CONTAINER}:${remote}" "$local_file"; then
  rm -f "$local_file"
  die "docker cp failed; archive left in the container at $remote"
fi
chmod 600 "$local_file"

# Verify the copy before the original is removed.
if ! tar -tzf "$local_file" >/dev/null 2>&1; then
  rm -f "$local_file"
  die "copied archive is not a valid tar.gz; original left in the container at $remote"
fi
cleanup_remote

size="$(wc -c <"$local_file" | tr -d ' ')"
log "backup written: $local_file (${size} bytes)"

# Retention: names embed the UTC timestamp, so lexical order is chronological.
shopt -s nullglob
archives=("${BACKUP_DIR%/}"/giftkeeper-*.tar.gz)
total=${#archives[@]}
if [ "$total" -gt "$KEEP" ]; then
  for old in "${archives[@]:0:$((total - KEEP))}"; do
    rm -f -- "$old"
    log "removed old backup $old"
  done
fi
