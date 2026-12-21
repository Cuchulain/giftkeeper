**Česky** · [English](reverse-proxy.en.md)

# Reverzní proxy, HTTPS a soukromá síť

GiftKeeper naslouchá na HTTP port 8080 a TLS neřeší. Pro produkci ho dejte za reverzní proxy, která se stará o HTTPS.

## Proč je HTTPS nutné

- Cookie relace je ve výchozím stavu `Secure` (`GIFTKEEPER_COOKIE_SECURE=true`) – prohlížeč ji přes prosté HTTP nepošle,
  přihlášení by nefungovalo.
- PWA (instalace na plochu, service worker, offline režim, sdílení z Androidu) funguje jen v zabezpečeném
  kontextu: HTTPS, výjimkou je `http://localhost`.
- Hesla by jinak putovala sítí nešifrovaně.

## Nastavení aplikace za proxy

| Proměnná | Hodnota | Proč |
|---|---|---|
| `GIFTKEEPER_PUBLIC_URL` | `https://gifts.example.com` | kontrola hlavičky `Origin` (ochrana CSRF) |
| `GIFTKEEPER_TRUST_PROXY` | `true` | klientská IP pro omezení přihlášení se bere z `X-Forwarded-For` |
| `GIFTKEEPER_COOKIE_SECURE` | `true` | výchozí |

`GIFTKEEPER_TRUST_PROXY=true` zapínejte **jen** když se k aplikaci nikdo nedostane jinak než přes proxy
(port 8080 nepublikovat do internetu). Jinak by si klient mohl hlavičku `X-Forwarded-For` podvrhnout a obejít omezení
počtu pokusů o přihlášení. Aplikace bere z `X-Forwarded-For` nejpravější nedůvěryhodnou adresu, proxy tedy musí
hlavičku **doplňovat** (připojit adresu klienta), ne ji zahazovat; příklady níže to dělají.

Proxy musí předávat původní hlavičku `Host` a umožnit nahrání fotografií (`GIFTKEEPER_MAX_UPLOAD_MB`, výchozí 10 MB;
limit těla v proxy nastavte alespoň na tuto hodnotu).

Proxy a aplikace musí sdílet Docker síť (`PROXY_NETWORK`, výchozí `proxy`), aplikace je v ní dostupná jako
`giftkeeper:8080`.

## Caddy

`Caddyfile` (Caddy sám získá a obnovuje certifikát Let's Encrypt, `X-Forwarded-For` předává):

```caddyfile
gifts.example.com {
    encode zstd gzip
    request_body {
        max_size 12MB
    }
    reverse_proxy giftkeeper:8080
}
```

Caddy musí běžet na síti `proxy` (v jeho compose souboru `networks: [proxy]`).

## Traefik

Štítky na službě `giftkeeper` (jsou připravené jako zakomentovaný blok v `compose.portainer.yaml`; upravte
hostname a názvy entrypointu a resolveru podle své konfigurace Traefiku):

```yaml
labels:
  traefik.enable: "true"
  traefik.docker.network: proxy
  traefik.http.routers.giftkeeper.rule: Host(`gifts.example.com`)
  traefik.http.routers.giftkeeper.entrypoints: websecure
  traefik.http.routers.giftkeeper.tls.certresolver: letsencrypt
  traefik.http.services.giftkeeper.loadbalancer.server.port: "8080"
```

Traefik připojuje `X-Forwarded-For` automaticky. Pokud za sebou řadíte další proxy (Cloudflare apod.),
nastavte `forwardedHeaders.trustedIPs` na entrypointu jen na adresy, kterým věříte.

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
        # nginx v Dockeru na síti `proxy`; mimo Docker použijte 127.0.0.1:8787
        proxy_pass http://giftkeeper:8080;
        proxy_set_header Host              $host;
        proxy_set_header X-Real-IP         $remote_addr;
        proxy_set_header X-Forwarded-For   $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
    }
}
```

`$proxy_add_x_forwarded_for` připojí adresu klienta za případnou existující hlavičku, což aplikace očekává.
Pokud nginx běží na hostiteli mimo Docker, odkomentujte v `compose.portainer.yaml` publikaci
`127.0.0.1:8787:8080` a použijte `proxy_pass http://127.0.0.1:8787;`.

## Soukromá síť: Tailscale

Pro rodinu často stačí, aby byla aplikace dostupná jen v soukromé síti.

1. V administraci Tailnetu zapněte **MagicDNS** a **HTTPS Certificates**.
2. Na hostiteli: `tailscale serve --bg --https=443 http://127.0.0.1:8787` (předpokládá publikovaný port
   `127.0.0.1:8787:8080`). Tailscale vystaví aplikaci na adrese `https://<stroj>.<tailnet>.ts.net` s platným certifikátem.
3. Nastavte `GIFTKEEPER_PUBLIC_URL=https://<stroj>.<tailnet>.ts.net`, `GIFTKEEPER_COOKIE_SECURE=true`.
   `GIFTKEEPER_TRUST_PROXY=true` ponechte, `tailscale serve` hlavičku `X-Forwarded-For` doplňuje.
4. Telefony musí být v Tailnetu (aplikace Tailscale) a pak otevřou adresu z bodu 2 – instalace PWA funguje.

Pozor: `tailscale funnel` by aplikaci zveřejnil na internetu; nepoužívejte ho bez `GIFTKEEPER_SETUP_TOKEN` a promyšlení rizik.

## Soukromá síť: Headscale

Headscale je vlastní řídicí server pro klienty Tailscale. MagicDNS tam funguje (jména zařízení v doméně
`base_domain`), ale Headscale **sám nevydává HTTPS certifikáty** pro tato jména. Prohlížeč pak PWA bez HTTPS neinstaluje.
Možnosti:

- Mít vlastní doménu (např. `gifts.example.com`), jejíž DNS záznam A ukazuje na adresu zařízení v tailnetu (soukromou
  adresu `100.64.x.y`), a na tomto zařízení provozovat Caddy/Traefik s certifikátem získaným pomocí **DNS-01 výzvy**
  (nevyžaduje veřejně dostupný port). Aplikace je pak dostupná jen z tailnetu, ale má platný certifikát.
- Nebo si v rodině nainstalovat vlastní certifikační autoritu na telefony; pro většinu rodin je to složitější než předchozí možnost.

V obou případech nastavte `GIFTKEEPER_PUBLIC_URL` na výslednou `https://` adresu a sdílejte Docker síť s proxy
jako u Caddy výše.
