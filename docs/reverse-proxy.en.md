[Česky](reverse-proxy.md) · **English**

# Reverse proxy, HTTPS, and private network

GiftKeeper listens on HTTP port 8080 and does not handle TLS. For production, put it behind a reverse proxy that takes care of HTTPS.

## Why HTTPS is required

- The session cookie is `Secure` by default (`GIFTKEEPER_COOKIE_SECURE=true`) – the browser will not send it over plain HTTP,
  so login would not work.
- The PWA (installing to the home screen, service worker, offline mode, sharing from Android) works only in a secure
  context: HTTPS, with `http://localhost` as the exception.
- Passwords would otherwise travel over the network unencrypted.

## Configuring the app behind a proxy

| Variable | Value | Why |
|---|---|---|
| `GIFTKEEPER_PUBLIC_URL` | `https://gifts.example.com` | check of the `Origin` header (CSRF protection) |
| `GIFTKEEPER_TRUST_PROXY` | `true` | the client IP for login rate limiting is taken from `X-Forwarded-For` |
| `GIFTKEEPER_COOKIE_SECURE` | `true` | default |

Enable `GIFTKEEPER_TRUST_PROXY=true` **only** when nobody can reach the app other than through the proxy
(do not publish port 8080 to the internet). Otherwise a client could forge the `X-Forwarded-For` header and bypass the limit
on login attempts. The app takes the rightmost untrusted address from `X-Forwarded-For`, so the proxy must
**append to** the header (add the client's address), not discard it; the examples below do this.

The proxy must pass through the original `Host` header and allow photo uploads (`GIFTKEEPER_MAX_UPLOAD_MB`, default 10 MB;
set the proxy's body limit to at least this value).

The proxy and the app must share a Docker network (`PROXY_NETWORK`, default `proxy`); the app is reachable on it as
`giftkeeper:8080`.

## Caddy

`Caddyfile` (Caddy obtains and renews the Let's Encrypt certificate itself and passes `X-Forwarded-For`):

```caddyfile
gifts.example.com {
    encode zstd gzip
    request_body {
        max_size 12MB
    }
    reverse_proxy giftkeeper:8080
}
```

Caddy must run on the `proxy` network (in its compose file `networks: [proxy]`).

## Traefik

Labels on the `giftkeeper` service (they are prepared as a commented-out block in `compose.portainer.yaml`; adjust
the hostname and the entrypoint and resolver names to your Traefik configuration):

```yaml
labels:
  traefik.enable: "true"
  traefik.docker.network: proxy
  traefik.http.routers.giftkeeper.rule: Host(`gifts.example.com`)
  traefik.http.routers.giftkeeper.entrypoints: websecure
  traefik.http.routers.giftkeeper.tls.certresolver: letsencrypt
  traefik.http.services.giftkeeper.loadbalancer.server.port: "8080"
```

Traefik adds `X-Forwarded-For` automatically. If you chain another proxy in front (Cloudflare etc.),
set `forwardedHeaders.trustedIPs` on the entrypoint to only the addresses you trust.

## nginx

```nginx
server {
    listen 443 ssl;
    http2 on;
    server_name gifts.example.com;

    ssl_certificate     /etc/letsencrypt/live/gifts.example.com/fullchain.pem;
    ssl_certificate_key /etc/letsencrypt/live/gifts.example.com/privkey.pem;

    client_max_body_size 12m;

    location / {
        # nginx in Docker on the `proxy` network; outside Docker use 127.0.0.1:8787
        proxy_pass http://giftkeeper:8080;
        proxy_set_header Host              $host;
        proxy_set_header X-Real-IP         $remote_addr;
        proxy_set_header X-Forwarded-For   $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
    }
}
```

`$proxy_add_x_forwarded_for` appends the client's address after any existing header, which is what the app expects.
If nginx runs on the host outside Docker, uncomment the `127.0.0.1:8787:8080` port publication in `compose.portainer.yaml`
and use `proxy_pass http://127.0.0.1:8787;`.

## Private network: Tailscale

For a family it is often enough for the app to be reachable only on a private network.

1. In the Tailnet admin console, enable **MagicDNS** and **HTTPS Certificates**.
2. On the host: `tailscale serve --bg --https=443 http://127.0.0.1:8787` (assumes the published port
   `127.0.0.1:8787:8080`). Tailscale exposes the app at `https://<machine>.<tailnet>.ts.net` with a valid certificate.
3. Set `GIFTKEEPER_PUBLIC_URL=https://<machine>.<tailnet>.ts.net` and `GIFTKEEPER_COOKIE_SECURE=true`.
   Keep `GIFTKEEPER_TRUST_PROXY=true`; `tailscale serve` adds the `X-Forwarded-For` header.
4. Phones must be in the Tailnet (the Tailscale app) and then open the address from step 2 – installing the PWA works.

Caution: `tailscale funnel` would expose the app on the internet; do not use it without `GIFTKEEPER_SETUP_TOKEN` and careful consideration of the risks.

## Private network: Headscale

Headscale is a self-hosted control server for Tailscale clients. MagicDNS works there (device names in the
`base_domain` domain), but Headscale **does not issue HTTPS certificates itself** for these names. The browser then will not install the PWA without HTTPS.
Options:

- Have your own domain (e.g. `gifts.example.com`) whose DNS A record points to the device's address in the tailnet (the private
  address `100.64.x.y`), and run Caddy/Traefik on that device with a certificate obtained via the **DNS-01 challenge**
  (it does not require a publicly reachable port). The app is then reachable only from the tailnet, but has a valid certificate.
- Or install your own certificate authority on the family's phones; for most families this is more complicated than the previous option.

In both cases set `GIFTKEEPER_PUBLIC_URL` to the resulting `https://` address and share a Docker network with the proxy
as in the Caddy section above.
