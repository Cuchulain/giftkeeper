[Česky](orbstack.md) · **English**

# Running locally in OrbStack

These steps also work with Docker Desktop or Docker on Linux; OrbStack is just the recommended option on macOS.

## Requirements

- OrbStack (or Docker with the Compose plugin); the `docker compose` command must work.
- Git and the source code of this repository.

## Starting

```sh
cd giftkeeper
docker compose up -d --build
```

The first build downloads the base images and compiles both the frontend and the backend, so it takes a few minutes;
later builds reuse the layer cache. Then open **<http://localhost:8787>** (host port 8787 is mapped to 8080 in the container).

What `compose.yaml` sets:

| Setting | Meaning |
|---|---|
| image `giftkeeper:local`, container `giftkeeper` | built from the local sources |
| volume `giftkeeper-data` → `/data` | database, photos, backups; the actual volume name is `giftkeeper_giftkeeper-data` |
| `GIFTKEEPER_COOKIE_SECURE=false` | a `Secure` cookie would not work on `http://localhost` |
| `read_only`, `tmpfs: /tmp`, `cap_drop: ALL`, `no-new-privileges` | container hardening |
| `mem_limit: 256m` | suggested limit; raise it if you upload many large photos |
| `restart: unless-stopped`, `stop_grace_period: 20s` | restart after OrbStack starts, time to close the database cleanly |

## First account

Open the app and create an administrator account (password of at least 10 characters). There is no default password.
The administrator adds further users in the app (Settings → Users).

## Day-to-day operation

```sh
docker compose ps                    # container status and health
docker compose logs -f giftkeeper    # logs
docker compose stop / start          # stop and start
docker compose restart               # restart
```

To change the configuration, create a `.env` file next to `compose.yaml` based on `.env.example` (e.g. `GIFTKEEPER_LOG=debug`)
or edit `environment` in `compose.yaml`; then run `docker compose up -d`.

## Updating

```sh
scripts/backup.sh                      # back up first (see docs/backup-restore.md)
git pull
docker compose up -d --build
```

Database migrations run automatically at startup. The data in the volume stays.

## Where the data is

The data lives in the container volume `giftkeeper_giftkeeper-data`. In OrbStack you can see it in the *Volumes* tab;
from the command line use `docker volume inspect giftkeeper_giftkeeper-data`. The volume is **not** deleted by
`docker compose stop`, `down` or `up --build`. It is deleted only by `docker compose down -v` or
`docker volume rm giftkeeper_giftkeeper-data`.

## Access from a phone and the network

- `ports: "8787:8080"` publishes the port on all host interfaces, so the app is also reachable from the local network
  at `http://<host-ip>:8787`. To restrict it to this computer, change the line to `"127.0.0.1:8787:8080"`.
- Over unencrypted HTTP outside `localhost` you **cannot install the PWA** or use the service worker
  (browsers require HTTPS). For a phone, use a reverse proxy or Tailscale with HTTPS,
  see [reverse-proxy.en.md](reverse-proxy.en.md); but then deploy according to [portainer.en.md](portainer.en.md)
  (with `GIFTKEEPER_COOKIE_SECURE=true`).

## Smoke test

`scripts/smoke-test.sh` builds the image, starts a **separate** instance (project `giftkeeper-smoke`, its own volume,
port 18787), runs through a basic scenario, restarts it, and finally deletes it together with its volume. It does not touch your regular instance
or its data. With `KEEP=1` it leaves the instance in place for manual inspection.

## Uninstalling

```sh
docker compose down -v        # deletes the container AND the data
docker image rm giftkeeper:local
```
