**Česky** · [English](README.en.md)

# GiftKeeper

Soukromý rodinný plánovač dárků pro vlastní hosting (self-hosted). Pomáhá s přípravou Yule, Vánoc,
narozenin, svátků a dalších příležitostí: kdo komu co koupí, kolik to stojí, v jakém je dárek stavu
(nápad → vybráno → objednáno → doručeno → zabaleno → předáno) a co ještě chybí. Každý člen rodiny má
vlastní účet a **dárky skryté před obdarovaným zůstanou skryté** – aplikace je nezobrazí ani
nepřímo (počty, součty, fotky, historie, exporty).

Aplikace je jeden malý kontejner (Rust server + webové PWA rozhraní, data v SQLite). Žádná cloudová
služba, žádná telemetrie, žádné externí fonty ani skripty.

## Funkce

- **Osoby a skupiny** – rodina, přátelé, vlastní skupiny; zájmy, velikosti, oblíbené barvy, poznámky, fotografie.
- **Události a šablony** – Yule (datum zimního slunovratu se spočítá astronomicky a jde upravit), Vánoce,
  narozeniny, svátky, výročí, vlastní. Klonování události z minulého roku včetně příjemců a rozpočtů.
- **Sezóny a přehled** – matice „osoba × událost“ ukáže, komu ještě chybí dárek, co je rozpracované a co hotové.
- **Dárky** – stavy a historie změn, priorita, ceny (odhad, skutečná, poštovné, vrácení peněz), stav platby,
  obchod, odkaz, číslo objednávky a sledování zásilky, očekávané doručení, místo ukrytí, fotografie.
- **Společné dárky** – jeden dárek pro více příjemců s rovným nebo ručním rozdělením ceny.
- **Nápady** – rychlé ukládání nápadů, včetně sdílení odkazu z Androidu přímo do aplikace.
- **Soukromí** – dárek může být soukromý, sdílený s rodinou, nebo sdílený jen s vybranými lidmi;
  obdarovaný (propojený účet) ho nevidí. Správce nemá k cizím dárkům v aplikaci žádný přístup navíc.
- **Rozpočty a statistiky** – rozpočet osoby, události, sezóny i roku; meziroční porovnání, rozpad podle kategorií,
  osob a měsíců. Všechny částky se počítají v celých setinách měny (žádná desetinná čísla); měnu instance volí
  správce (výchozí CZK).
- **Offline a synchronizace** – PWA se instaluje na plochu telefonu, data se ukládají lokálně a změny
  se synchronizují po návratu připojení; konflikty se řeší dialogem, nic se nepřepíše potichu.
- **Export a záloha** – CSV (pro české Excel) a JSON, import JSON, tisk přehledu, záloha a obnova celé instance.
- **Více uživatelů** – registraci vytváří jen správce; české a anglické rozhraní, světlý a tmavý režim.

## Snímky obrazovky

> Snímky vznikají při integračním testování a ukládají se do `docs/screenshots/`.

| | |
|---|---|
| ![Přehled](docs/screenshots/dashboard.png) | ![Sezónní přehled](docs/screenshots/season-overview.png) |
| ![Detail dárku](docs/screenshots/gift-detail.png) | ![Mobilní zobrazení](docs/screenshots/mobile.png) |

## Rychlý start (OrbStack / Docker, lokálně)

Potřebujete Docker s pluginem Compose (na macOS doporučujeme [OrbStack](https://orbstack.dev)).

```sh
git clone https://github.com/Cuchulain/giftkeeper.git giftkeeper
cd giftkeeper
docker compose up -d --build
```

Aplikace běží na **<http://localhost:8787>**. Podrobně v [docs/orbstack.md](docs/orbstack.md).

### První účet

Při prvním otevření aplikace nabídne vytvoření účtu správce (uživatelské jméno, zobrazované jméno,
heslo alespoň 10 znaků). Žádné výchozí heslo neexistuje. Po vytvoření prvního účtu už se
nikdo další sám zaregistrovat nemůže; další lidi přidává správce v nastavení aplikace.
Na veřejně dostupné instanci nastavte proměnnou `GIFTKEEPER_SETUP_TOKEN` – bez ní zadaného
při zakládání účtu se správce vytvořit nepodaří (viz [docs/portainer.md](docs/portainer.md)).

### Spuštění, zastavení, aktualizace

```sh
docker compose stop                 # zastavit (data zůstávají)
docker compose start                # znovu spustit
docker compose logs -f giftkeeper   # logy
docker compose down                 # odstranit kontejner, data v kontejnerovém svazku zůstanou

git pull && docker compose up -d --build   # aktualizace na novou verzi
```

**Pozor:** `docker compose down -v` smaže i svazek s daty (databáze a fotografie).
Před aktualizací si udělejte zálohu.

### Zapomenuté heslo

Správce může jiným uživatelům nastavit nové heslo v aplikaci. Pokud heslo ztratil sám správce,
nastavte ho na serveru (heslo se čte ze standardního vstupu, nedostane se do historie příkazů):

```sh
read -rs NEW_PASSWORD && printf '%s' "$NEW_PASSWORD" | docker exec -i giftkeeper /app/giftkeeper set-password <uzivatelske-jmeno>
```

## Záloha a obnova

Záloha obsahuje celou databázi a fotografie, tedy **i dárky skryté před obdarovanými**; uchovávejte ji jako
heslo. Tři způsoby:

- v aplikaci (správce: stažení zálohy a nahrání k obnově),
- příkazem `giftkeeper backup` uvnitř kontejneru,
- pravidelně z cronu na hostiteli: `scripts/backup.sh` a obnova `scripts/restore.sh <archiv>`.

Podrobně v [docs/backup-restore.md](docs/backup-restore.md).

## Produkce (Portainer + reverzní proxy)

Pro VPS slouží `compose.portainer.yaml`: hotový víceplatformní image z GitHub Container Registry
(`ghcr.io/cuchulain/giftkeeper`), žádný publikovaný port, připojení k externí síti reverzní proxy,
zpevněný kontejner (non-root, read-only rootfs, `cap_drop: ALL`). Výchozí produkční adresa je
`https://darky.rebma.cz` a výchozí tag pro průběžné nasazování je `edge`. Workflow
`.github/workflows/docker.yml` po pushi do `main` publikuje image do GHCR a při nastaveném secretu
`PORTAINER_WEBHOOK_URL` zavolá Portainer webhook pro redeploy stacku. Postup v
[docs/portainer.md](docs/portainer.md), příklady Caddy/Traefik/nginx a poznámky k Tailscale/Headscale v
[docs/reverse-proxy.md](docs/reverse-proxy.md).

## Dokumentace

| Dokument | Obsah |
|---|---|
| [docs/user-guide.cs.md](docs/user-guide.cs.md) | uživatelská příručka |
| [docs/orbstack.md](docs/orbstack.md) | lokální provoz v OrbStacku |
| [docs/portainer.md](docs/portainer.md) | nasazení přes Portainer |
| [docs/reverse-proxy.md](docs/reverse-proxy.md) | HTTPS, Caddy, Traefik, nginx, Tailscale/Headscale |
| [docs/android-pwa.md](docs/android-pwa.md) | instalace na Android, sdílení do aplikace, offline |
| [docs/backup-restore.md](docs/backup-restore.md) | zálohy a obnova |
| [SECURITY.md](SECURITY.md) | bezpečnostní model, hlášení zranitelností |
| [docs/development.md](docs/development.md) | vývoj, testy, struktura projektu |
| [docs/api.md](docs/api.md) | REST a synchronizační API (kontrakt) |
| [docs/architecture.md](docs/architecture.md) | architektura a rozhodnutí |
| [CHANGELOG.md](CHANGELOG.md) | historie změn |

## Licence

GiftKeeper je svobodný software pod licencí **GNU Affero General Public License v3.0 nebo novější**
(AGPL-3.0-or-later), viz [LICENSE](LICENSE). Pokud upravenou verzi provozujete jako službu pro další lidi,
musíte jim nabídnout zdrojové kódy své verze.
