**Česky** · [English](orbstack.en.md)

# Lokální provoz v OrbStacku

Postup platí i pro Docker Desktop nebo Docker na Linuxu; OrbStack je jen doporučená varianta na macOS.

## Požadavky

- OrbStack (nebo Docker s pluginem Compose), příkaz `docker compose` musí fungovat.
- Git a zdrojový kód tohoto repozitáře.

## Spuštění

```sh
cd giftkeeper
docker compose up -d --build
```

První sestavení stáhne základní image a přeloží frontend i backend, takže trvá několik minut; další
sestavení využijí cache vrstev. Potom otevřete **<http://localhost:8787>** (port 8787 hostitele se mapuje na 8080 v kontejneru).

Co `compose.yaml` nastavuje:

| Nastavení | Význam |
|---|---|
| image `giftkeeper:local`, kontejner `giftkeeper` | sestaveno z lokálních zdrojů |
| svazek `giftkeeper-data` → `/data` | databáze, fotografie, zálohy; skutečný název svazku je `giftkeeper_giftkeeper-data` |
| `GIFTKEEPER_COOKIE_SECURE=false` | na `http://localhost` by `Secure` cookie nefungovala |
| `read_only`, `tmpfs: /tmp`, `cap_drop: ALL`, `no-new-privileges` | zpevnění kontejneru |
| `mem_limit: 256m` | návrh limitu; zvyšte, pokud nahráváte mnoho velkých fotografií |
| `restart: unless-stopped`, `stop_grace_period: 20s` | restart po startu OrbStacku, čas na řádné zavření databáze |

## První účet

Otevřete aplikaci a vytvořte účet správce (heslo alespoň 10 znaků). Žádné výchozí heslo neexistuje.
Další uživatele přidává správce v aplikaci (Nastavení → Uživatelé).

## Každodenní provoz

```sh
docker compose ps                    # stav a zdraví kontejneru
docker compose logs -f giftkeeper    # logy
docker compose stop / start          # zastavení a spuštění
docker compose restart               # restart
```

Změna konfigurace: vytvořte vedle `compose.yaml` soubor `.env` podle `.env.example` (např. `GIFTKEEPER_LOG=debug`)
nebo upravte `environment` v `compose.yaml`; poté `docker compose up -d`.

## Aktualizace

```sh
scripts/backup.sh                      # nejdřív záloha (viz docs/backup-restore.md)
git pull
docker compose up -d --build
```

Databázové migrace proběhnou automaticky při startu. Data ve svazku zůstávají.

## Kde jsou data

Data leží v kontejnerovém svazku `giftkeeper_giftkeeper-data`. V OrbStacku ho uvidíte v záložce *Volumes*;
z příkazové řádky `docker volume inspect giftkeeper_giftkeeper-data`. Svazek se **nemaže** příkazy
`docker compose stop`, `down` ani `up --build`. Smaže ho až `docker compose down -v` nebo
`docker volume rm giftkeeper_giftkeeper-data`.

## Dostupnost z telefonu a sítě

- `ports: "8787:8080"` publikuje port na všech rozhraních hostitele, takže aplikace je dostupná i z místní sítě
  na `http://<ip-hostitele>:8787`. Chcete-li ji omezit na tento počítač, změňte řádek na `"127.0.0.1:8787:8080"`.
- Po nešifrovaném HTTP mimo `localhost` **nelze nainstalovat PWA** ani používat service worker
  (prohlížeče to vyžadují HTTPS). Pro telefon použijte reverzní proxy nebo Tailscale s HTTPS,
  viz [reverse-proxy.md](reverse-proxy.md); pak ale nasazujte podle [portainer.md](portainer.md)
  (s `GIFTKEEPER_COOKIE_SECURE=true`).

## Smoke test

`scripts/smoke-test.sh` sestaví image, spustí **oddělenou** instanci (projekt `giftkeeper-smoke`, vlastní svazek,
port 18787), projde základní scénář, restartuje ji a nakonec ji i se svazkem smaže. Vaši běžnou instanci
ani její data se netýká. S `KEEP=1` instanci ponechá k ruční kontrole.

## Odinstalace

```sh
docker compose down -v        # smaže kontejner I data
docker image rm giftkeeper:local
```
