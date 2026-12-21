[Česky](README.md) · **English**

# GiftKeeper

A private, self-hosted family gift planner. It helps you prepare Yule, Christmas, birthdays, name days
and other occasions: who buys what for whom, how much it costs, what state each gift is in
(idea → chosen → ordered → delivered → wrapped → handed over) and what is still missing. Every family
member has their own account, and **gifts hidden from the recipient stay hidden** – the app does not show
them even indirectly (counts, totals, photos, history, exports).

The app is a single small container (Rust server + web PWA interface, data in SQLite). No cloud
service, no telemetry, no external fonts or scripts.

## Features

- **People and groups** – family, friends, custom groups; interests, sizes, favorite colors, notes, photos.
- **Events and templates** – Yule (the date of the winter solstice is calculated astronomically and can be edited), Christmas,
  birthdays, name days, anniversaries, custom events. Cloning an event from last year, including recipients and budgets.
- **Seasons and overview** – a "person × event" matrix shows who still needs a gift, what is in progress and what is done.
- **Gifts** – statuses and change history, priority, prices (estimate, actual, shipping, refund), payment status,
  store, link, order number and shipment tracking, expected delivery, hiding place, photos.
- **Shared gifts** – one gift for several recipients with an equal or manual split of the price.
- **Ideas** – quick idea capture, including sharing a link from Android straight into the app.
- **Privacy** – a gift can be private, shared with the family, or shared only with selected people;
  the recipient (linked account) cannot see it. The administrator has no extra access to other people's gifts in the app.
- **Budgets and statistics** – budget per person, event, season and year; year-over-year comparison, breakdown by category,
  person and month. All amounts are calculated in whole hundredths of the currency (no decimal numbers); the
  administrator chooses the instance currency (default CZK).
- **Offline and sync** – the PWA installs to the phone's home screen, data is stored locally and changes
  are synchronized when the connection returns; conflicts are resolved through a dialog, nothing is silently overwritten.
- **Export and backup** – CSV (for Czech Excel) and JSON, JSON import, printing the overview, backup and restore of the whole instance.
- **Multiple users** – only the administrator creates accounts; Czech and English interface, light and dark mode.

## Screenshots

> The screenshots are produced during integration testing and saved to `docs/screenshots/`.

| | |
|---|---|
| ![Dashboard](docs/screenshots/dashboard.png) | ![Season overview](docs/screenshots/season-overview.png) |
| ![Gift detail](docs/screenshots/gift-detail.png) | ![Mobile view](docs/screenshots/mobile.png) |

## Quick start (OrbStack / Docker, local)

You need Docker with the Compose plugin (on macOS we recommend [OrbStack](https://orbstack.dev)).

```sh
git clone https://github.com/Cuchulain/giftkeeper.git giftkeeper
cd giftkeeper
docker compose up -d --build
```

The app runs at **<http://localhost:8787>**. Details in [docs/orbstack.en.md](docs/orbstack.en.md).

### First account

On first launch the app offers to create an administrator account (username, display name,
password of at least 10 characters). There is no default password. Once the first account is created,
nobody else can register on their own; the administrator adds further people in the app settings.
On a publicly reachable instance set the `GIFTKEEPER_SETUP_TOKEN` variable – without it being entered
when the account is created, the administrator cannot be created (see [docs/portainer.en.md](docs/portainer.en.md)).

### Start, stop, update

```sh
docker compose stop                 # stop (data is kept)
docker compose start                # start again
docker compose logs -f giftkeeper   # logs
docker compose down                 # remove the container, data in the container volume is kept

git pull && docker compose up -d --build   # update to a new version
```

**Warning:** `docker compose down -v` also deletes the volume with the data (database and photos).
Make a backup before updating.

### Forgotten password

The administrator can set a new password for other users in the app. If the administrator themselves
lost the password, set it on the server (the password is read from standard input and does not end up in the command history):

```sh
read -rs NEW_PASSWORD && printf '%s' "$NEW_PASSWORD" | docker exec -i giftkeeper /app/giftkeeper set-password <uzivatelske-jmeno>
```

## Backup and restore

A backup contains the whole database and the photos, so **including gifts hidden from recipients**; treat it like
a password. Three ways:

- in the app (administrator: download a backup and upload one to restore),
- with the `giftkeeper backup` command inside the container,
- regularly from cron on the host: `scripts/backup.sh` and restore with `scripts/restore.sh <archive>`.

Details in [docs/backup-restore.en.md](docs/backup-restore.en.md).

## Production (Portainer + reverse proxy)

For a VPS use `compose.portainer.yaml`: a ready-made multi-platform image from GitHub Container Registry
(`ghcr.io/cuchulain/giftkeeper`), no published port, connection to the reverse proxy's external network,
a hardened container (non-root, read-only rootfs, `cap_drop: ALL`). The default production address is
`https://darky.rebma.cz` and the default tag for continuous deployment is `edge`. After a push to `main`, the workflow
`.github/workflows/docker.yml` publishes the image to GHCR and, if the secret
`PORTAINER_WEBHOOK_URL` is set, calls the Portainer webhook to redeploy the stack. The procedure is in
[docs/portainer.en.md](docs/portainer.en.md); Caddy/Traefik/nginx examples and notes on Tailscale/Headscale are in
[docs/reverse-proxy.en.md](docs/reverse-proxy.en.md).

## Documentation

| Document | Contents |
|---|---|
| [docs/user-guide.en.md](docs/user-guide.en.md) | user guide |
| [docs/orbstack.en.md](docs/orbstack.en.md) | running locally in OrbStack |
| [docs/portainer.en.md](docs/portainer.en.md) | deployment via Portainer |
| [docs/reverse-proxy.en.md](docs/reverse-proxy.en.md) | HTTPS, Caddy, Traefik, nginx, Tailscale/Headscale |
| [docs/android-pwa.en.md](docs/android-pwa.en.md) | installing on Android, sharing into the app, offline |
| [docs/backup-restore.en.md](docs/backup-restore.en.md) | backups and restore |
| [SECURITY.en.md](SECURITY.en.md) | security model, reporting vulnerabilities |
| [docs/development.en.md](docs/development.en.md) | development, tests, project structure |
| [docs/api.md](docs/api.md) | REST and sync API (contract) |
| [docs/architecture.en.md](docs/architecture.en.md) | architecture and decisions |
| [CHANGELOG.en.md](CHANGELOG.en.md) | change history |

## License

GiftKeeper is free software licensed under the **GNU Affero General Public License v3.0 or later**
(AGPL-3.0-or-later), see [LICENSE](LICENSE). If you run a modified version as a service for other people,
you must offer them the source code of your version.
