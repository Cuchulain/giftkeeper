[Česky](portainer.md) · **English**

# Deploying with Portainer

The production stack is in `compose.portainer.yaml`. It uses a prebuilt image from the GitHub Container Registry,
builds nothing on the server, and publishes no port – traffic arrives through a reverse proxy on a shared Docker network.

## Prerequisites

- A Docker host with Portainer and a reverse proxy (Caddy, Traefik, nginx…), see [reverse-proxy.en.md](reverse-proxy.en.md).
- An external Docker network that the proxy shares with the applications. On the target host it is `frontend-proxy`.
  If it does not exist yet:

  ```sh
  docker network create frontend-proxy
  ```

- A published image `ghcr.io/<owner>/giftkeeper`. The workflow `.github/workflows/docker.yml` builds it for
  both `linux/amd64` and `linux/arm64`. If the package in GHCR is private, add in Portainer
  *Registries → Add registry → GitHub Container Registry* with a personal token that has the `read:packages` permission
  (or make the package public on GitHub).

## Creating the stack

*Stacks → Add stack*, and one of these options:

1. **Repository** – the repository URL, *Compose path* `compose.portainer.yaml`. Changes in the repository can be pulled manually
   with the *Pull and redeploy* button.
2. **Web editor** – paste the contents of `compose.portainer.yaml`.

Enter these in *Environment variables* (the full list with descriptions is in `.env.example`):

| Variable | Meaning | Default |
|---|---|---|
| `GHCR_OWNER` | **required**: owner of the image in GHCR, lowercase | – |
| `GIFTKEEPER_VERSION` | image tag: `0.2.0`, `latest`, `edge` | `edge` |
| `PROXY_NETWORK` | name of the proxy's external network | `frontend-proxy` |
| `GIFTKEEPER_DOMAIN` | hostname for the caddy-docker-proxy label | `darky.rebma.cz` |
| `GIFTKEEPER_PUBLIC_URL` | public address for the `Origin` check | `https://darky.rebma.cz` |
| `GIFTKEEPER_SETUP_TOKEN` | secret string for creating the first account | not set |
| `GIFTKEEPER_TRUST_PROXY` | `true` if the app is reachable only through the proxy | `true` |
| `GIFTKEEPER_COOKIE_SECURE` | `true` with HTTPS | `true` |
| `GIFTKEEPER_SESSION_TTL_DAYS`, `GIFTKEEPER_MAX_UPLOAD_MB`, `GIFTKEEPER_LOG`, `GIFTKEEPER_LOG_FORMAT` | see `.env.example` | 30, 10, `info`, `json` |

For continuous deployment from the `main` branch use `GIFTKEEPER_VERSION=edge` (the default). For a stable release
you can pin a specific version (`GIFTKEEPER_VERSION=0.2.0`). It is better not to enter an empty value for `GIFTKEEPER_SETUP_TOKEN`
at all.

The stack creates the container `giftkeeper` and the volume `giftkeeper_giftkeeper-data` (the prefix is the stack name
`giftkeeper`; name the stack the same in Portainer, otherwise the volume will have a different name).

## First run

1. Before deploying, set `GIFTKEEPER_SETUP_TOKEN` (e.g. the output of `openssl rand -hex 24`).
2. Open the public address of the app. The form for creating the administrator asks for a username, name, password
   (≥ 10 characters), and the **setup token**.
3. Once the first account exists, setup no longer works; you can remove the token from the stack and redeploy it.
4. The administrator adds further users in the app.

## Automatic deployment from GitHub

After a push to `main`, the workflow `.github/workflows/docker.yml` builds the multi-arch image `ghcr.io/<owner>/giftkeeper:edge`,
publishes the manifest to GHCR, and calls the Portainer webhook stored in the GitHub secret `PORTAINER_WEBHOOK_URL`.

Steps:

1. In Portainer, create the stack `giftkeeper` from the repository, *Compose path* `compose.portainer.yaml`.
2. Set the stack variables:
   - `GHCR_OWNER=<lowercase-github-owner>`
   - `GIFTKEEPER_VERSION=edge`
   - `PROXY_NETWORK=frontend-proxy`
   - `GIFTKEEPER_DOMAIN=darky.rebma.cz`
   - `GIFTKEEPER_PUBLIC_URL=https://darky.rebma.cz`
   - `GIFTKEEPER_SETUP_TOKEN=<one-time long token>` (only until the first account is created)
3. Enable the webhook on the stack and enable *Re-pull image* (`AutoUpdate.ForcePullImage`). Without it the webhook
   redeploys the stack with the old image, because the `edge` tag does not change.
4. In GitHub, set the repository secret `PORTAINER_WEBHOOK_URL` to the webhook URL.
5. A push to `main` or a manual `workflow_dispatch` builds the image and triggers a redeploy via the webhook.

The repository is private, so Portainer needs to authenticate to git: the stack's GitOps source
(*GitOps → Sources*) must use a shared Git credential with a token that has read access
to the repository. The image in GHCR is public, so no registry login is needed.
Do not show the webhook URL to anyone; it triggers a redeploy without authentication. If it leaks, generate
a new webhook on the stack and update the secret.

## Manual update

1. Make a backup ([backup-restore.en.md](backup-restore.en.md)).
2. Change `GIFTKEEPER_VERSION` to the new version and use *Update the stack* with *Re-pull image* enabled.
3. Database migrations run at startup; follow the progress in the container log, and the status in Portainer must be `healthy`.

## Rolling back to an older version

You set an older version of the app the same way, by changing `GIFTKEEPER_VERSION`. If the new version has meanwhile performed a database
migration, **there is no guarantee that the older version can read the new schema**. A safe rollback therefore means: stop the stack,
restore the backup taken before the update (`scripts/restore.sh` or [backup-restore.en.md](backup-restore.en.md)),
set the older version, and start the stack.

## Backups from the server

`scripts/backup.sh` works with the container `giftkeeper`, so it also works for this stack (cron on the host).
Run `scripts/restore.sh` for Portainer with `COMPOSE_FILE=` (empty), so that it stops and starts
the container via `docker stop/start`; you then do not need to change anything about the stack in Portainer.

## Hardening

The stack already sets `read_only: true`, `tmpfs: /tmp`, `cap_drop: ALL`, `no-new-privileges`, and `mem_limit: 256m`.
Port 8080 is not published; caddy-docker-proxy uses the labels `caddy`, `caddy.reverse_proxy`, and
`caddy_ingress_network`. The optional line `127.0.0.1:8787:8080` in the file is commented out for the case
that the proxy runs directly on the host.
