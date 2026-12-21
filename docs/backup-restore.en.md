[Česky](backup-restore.md) · **English**

# Backup and restore

All GiftKeeper data is in the container's `/data` volume: the SQLite database `giftkeeper.db`, photos
in `photos/`, backups in `backups/`, and any staged restore in `restore/`.

> **A backup contains everything, including gifts hidden from recipients and private notes.**
> Treat it like a password (see [SECURITY.en.md](../SECURITY.en.md)); preferably encrypt it when it leaves your home.

## What is in the archive

A `*.tar.gz` file contains:

| Item | Contents |
|---|---|
| `manifest.json` | description of the archive (checked during restore) |
| `giftkeeper.db` | a consistent database snapshot created with `VACUUM INTO` (it can be taken while the app is running) |
| `photos/*` | uploaded photos |

The database includes users (password hashes), people, events, gifts, budgets, and session records;
after a restore, logins that were valid at the moment of the backup may therefore remain valid.

## 1. Backup in the app

A signed-in **administrator**: *Settings → Backup and restore (administrator) → Download backup*. The browser downloads the archive
(`GET /api/admin/backup`). Suitable for a one-off download, e.g. before an update.

## 2. Backup by command

```sh
docker exec giftkeeper /app/giftkeeper backup --output /data/backups/giftkeeper-$(date -u +%Y%m%dT%H%M%SZ).tar.gz
docker cp giftkeeper:/data/backups/giftkeeper-<time>.tar.gz ./backups/
```

The archive stays in the volume in `/data/backups/`. The image is distroless and contains neither a shell nor `rm`, so you cannot
delete it from the container via `docker exec`; the script below does that.

## 3. Regular backup from cron on the host

`scripts/backup.sh` does everything for you: it creates the archive in the container, copies it to the host into `${BACKUP_DIR:-./backups}`
(permissions 600), verifies that it is readable, deletes it from the volume, and keeps the last `${KEEP:-14}` archives on the host.

```sh
BACKUP_DIR=/srv/backups/giftkeeper KEEP=30 /opt/giftkeeper/scripts/backup.sh
```

Example for cron (every night at 2:30):

```cron
30 2 * * * BACKUP_DIR=/srv/backups/giftkeeper /opt/giftkeeper/scripts/backup.sh >>/var/log/giftkeeper-backup.log 2>&1
```

Variables: `CONTAINER` (default `giftkeeper`), `BACKUP_DIR`, `KEEP`, `CLEANUP_IMAGE` (default `busybox:stable`, a short-lived
container that deletes the archive from the volume; if it fails, the script reports it and the archive stays in the volume).
The script uses only `bash`, `docker`, and `tar` and works on Linux and macOS.

Also copy the host folder with the archives off the server (rsync, restic, rclone…): a backup on the same disk
does not protect against that disk failing. Store it encrypted.

## Restore

**A restore overwrites the current data.** Back up the current state first to be safe (the `restore.sh` script tries to do this itself, see below).

### A. With the script (recommended)

```sh
scripts/restore.sh backups/giftkeeper-20261220T023000Z.tar.gz
```

The script asks for confirmation (skip it with `--yes`), stops the container (via `docker compose`, or `docker stop`),
starts a one-off container of the same image with the volume attached and the archive mounted read-only
(`/app/giftkeeper restore /restore/<file>`), and then starts the container again. Before overwriting, it tries to save
the current state into the volume as `/data/backups/pre-restore-<time>.tar.gz`.

Variables: `CONTAINER` (default `giftkeeper`), `COMPOSE_FILE` (default `compose.yaml` in the repository; an empty
value = just `docker stop/start`, suitable for a Portainer stack).

### B. Manually with a command

The server must be stopped:

```sh
docker compose stop
docker run --rm --network none --read-only --tmpfs /tmp --user 65532:65532 \
  -v giftkeeper_giftkeeper-data:/data -v "$PWD/backups":/restore:ro \
  --entrypoint /app/giftkeeper giftkeeper:local restore /restore/giftkeeper-20261220T023000Z.tar.gz
docker compose start
```

For a production stack, replace the image name (`ghcr.io/<owner>/giftkeeper:<version>`) and the volume according to `docker volume ls`.

### C. In the app

Administrator: *Settings → Backup and restore (administrator) → Upload backup to restore*. The server checks the archive (manifest, SQLite
integrity check, schema version) and stages it as `/data/restore/pending.tar.gz` (response `202 {"staged": true}`).
The restore is **performed at the next startup**, so restart the container:

```sh
docker restart giftkeeper
```

## Verifying a restore (test it!)

A backup you have never restored is just hope. Try the restore into a **separate** instance; your data will not be touched:

```sh
docker volume create gk-restore-test
docker run --rm --network none --read-only --tmpfs /tmp --user 65532:65532 \
  -v gk-restore-test:/data -v "$PWD/backups":/restore:ro \
  --entrypoint /app/giftkeeper giftkeeper:local restore /restore/<archive>.tar.gz
docker run --rm --read-only --tmpfs /tmp -p 127.0.0.1:18788:8080 \
  -e GIFTKEEPER_COOKIE_SECURE=false -v gk-restore-test:/data giftkeeper:local
# in the browser http://127.0.0.1:18788, sign in with the original credentials, check the data; then Ctrl+C and:
docker volume rm gk-restore-test
```

## What else to back up

The configuration (stack variables, `.env`) and the Caddyfile or other proxy settings. Secrets (e.g. `GIFTKEEPER_SETUP_TOKEN`)
do not belong in the archive and are not in it.
