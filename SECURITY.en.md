[Česky](SECURITY.md) · **English**

# Security

## Reporting vulnerabilities

Please **do not report a vulnerability in a public issue**. Use the repository's private reporting
(GitHub: *Security → Report a vulnerability*) or contact the repository maintainer directly.
Include the version (`GET /api/health` returns `version`), steps to reproduce and the impact. We will acknowledge receipt,
fix the vulnerability and agree with you on a date before publishing. Only the latest released version is supported.

## Security model

GiftKeeper is intended for a small group of people who trust each other (a family). The goals are:
1. that no outsider gets to the data,
2. that a family member does not reveal a surprise by mistake or out of curiosity,
3. that a bug in one part does not cause a leak elsewhere (object-level checks, hardened container).

### Accounts and sessions

- Passwords are stored as **Argon2id** (default parameters of the `argon2` library). Length 10–256 characters.
  There is no default password and no public registration; accounts are created by the administrator.
- The session token has 256 bits of randomness and lives in the browser in the `gk_session` cookie
  (`HttpOnly`, `SameSite=Lax`, `Secure` when `GIFTKEEPER_COOKIE_SECURE=true`, which is the default). Only the SHA-256
  hash of the token is stored in the database. Validity is sliding (`GIFTKEEPER_SESSION_TTL_DAYS`, default 30 days).
  Changing the password or disabling the account revokes the user's other sessions.
- **CSRF**: every write request (except creating the administrator and logging in) must carry an `X-CSRF-Token` header
  bound to the session; in addition, `Origin` is checked against the host or `GIFTKEEPER_PUBLIC_URL`.
- **Password-guessing limits**: after 5 failed logins within 15 minutes (per IP and username, and per IP)
  the response is 429 with a growing delay (at most 15 minutes). The error message is the same for a nonexistent
  user and a wrong password. The IP address is taken from `X-Forwarded-For` only when `GIFTKEEPER_TRUST_PROXY=true`;
  enable it only if the app is reachable exclusively through your reverse proxy, otherwise an attacker can
  spoof the IP address and bypass the limit.
- The first administrator can be created only while no user exists; `GIFTKEEPER_SETUP_TOKEN` locks this window
  with a secret string (recommended for anything reachable from the internet).

### Headers and CSP

All responses carry:

```
Content-Security-Policy: default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline';
  img-src 'self' data: blob:; connect-src 'self'; font-src 'self'; manifest-src 'self'; worker-src 'self';
  object-src 'none'; base-uri 'self'; form-action 'self'; frame-ancestors 'none'
X-Content-Type-Options: nosniff
X-Frame-Options: DENY
Referrer-Policy: same-origin
Permissions-Policy: camera=(), microphone=(), geolocation=()
```

`/api/*` additionally has `Cache-Control: no-store`. The app uses no inline scripts, external scripts, fonts or CDNs,
so `script-src 'self'` stays strict (this is the XSS protection, which does not depend on styles).

**Why `style-src 'unsafe-inline'`:** the interface sets styles directly on elements (`style="…"`),
for example colors of people and events chosen by the user, widths of budget indicators or component transitions. `style`
attributes cannot be allowed in CSP any other way than `'unsafe-inline'` (nonces and hashes do not work for them). The risk is limited: inline styles
do not allow running code; scripts remain forbidden.

### Photo uploads

The file type is determined from magic bytes (JPEG, PNG, WebP), not from the name or `Content-Type`. The server decodes
the image, applies the EXIF orientation, downscales it to at most 1600 px and **re-encodes it as JPEG** – metadata
including EXIF and GPS disappears this way. An image over 40 megapixels or over `GIFTKEEPER_MAX_UPLOAD_MB` is rejected.
Files live in `/data/photos/`, never in the folder with static files.

### Object-level permissions

Every record is checked individually, not only at the endpoint level. Gift visibility is computed in a single place
in the code (`backend/src/privacy.rs`) and used by all listings, searches, overviews, statistics, budgets,
photos, history, exports and sync. A hidden gift responds with `404` (not `403`), so its existence
is not revealed. The administrator role does not give access to other people's hidden gifts. SQL queries are parameterized;
dynamic parts (column names, ordering) come only from whitelists. Logs contain no passwords, tokens, cookies,
gift names or note contents.

### Container

The image is built on distroless (no shell or package manager) and runs as user 65532; the recommended
deployment uses a read-only root filesystem, `tmpfs` for `/tmp`, `cap_drop: ALL` and
`no-new-privileges`. Writes go only to the `/data` volume.

## Privacy boundary – what the app cannot guarantee

**Surprise protection is enforced by the application, not by encryption.** Data is **not end-to-end encrypted**.

- Anyone with access to the server, the database or the `/data` volume (the server administrator, anyone with `docker exec` rights,
  access to Portainer or to the backup file) **can read everything, including gifts hidden from recipients**
  and private notes. If the server administrator is also a recipient, the surprise is not protected.
- The "administrator" role in the app gives nothing extra for other people's gifts, but a person who administers the app on the server does.
- **Backups contain everything** (database and photos) – protect them like a password, ideally encrypt them
  (e.g. `age`, `gpg`, an encrypted disk) and do not leave them in shared folders.
- A recipient who is also a logged-in user must not see a gift even indirectly. Beware of what gives
  the recipient away outside the app, though: a shared screen, a printed overview, a trace in the browser history
  or synchronized local data on a shared device (local account data is deleted after logout).

## Operational recommendations

- Run it exclusively over HTTPS (Caddy, Traefik, nginx, Tailscale) and keep `GIFTKEEPER_COOKIE_SECURE=true`.
- Set `GIFTKEEPER_PUBLIC_URL` and `GIFTKEEPER_SETUP_TOKEN`; set `GIFTKEEPER_TRUST_PROXY=true` only behind a proxy.
- Do not publish port 8080 to the internet without a proxy; for private use consider a private network (VPN) (Tailscale/Headscale).
- Back up regularly (`scripts/backup.sh`) and try out the restore, see [docs/backup-restore.en.md](docs/backup-restore.en.md).
- Update to new image versions; follow [CHANGELOG.en.md](CHANGELOG.en.md).
- Use unique passwords and disable a family member's account when they leave.
