**Česky** · [English](backup-restore.en.md)

# Záloha a obnova

Všechna data GiftKeeperu jsou ve svazku `/data` kontejneru: SQLite databáze `giftkeeper.db`, fotografie
v `photos/`, zálohy v `backups/` a případná připravená obnova v `restore/`.

> **Záloha obsahuje všechno, včetně dárků skrytých před obdarovanými a soukromých poznámek.**
> Uchovávejte ji jako heslo (viz [SECURITY.md](../SECURITY.md)); mimo domov ji raději šifrujte.

## Co je v archivu

Soubor `*.tar.gz` obsahuje:

| Položka | Obsah |
|---|---|
| `manifest.json` | popis archivu (kontroluje se při obnově) |
| `giftkeeper.db` | konzistentní snímek databáze vytvořený příkazem `VACUUM INTO` (lze ho pořídit za běhu aplikace) |
| `photos/*` | nahrané fotografie |

Databáze zahrnuje uživatele (hashe hesel), osoby, události, dárky, rozpočty i záznamy relací;
po obnově proto mohou zůstat přihlášení platná, která existovala v okamžiku zálohy.

## 1. Záloha v aplikaci

Přihlášený **správce**: *Nastavení → Záloha a obnova (správce) → Stáhnout zálohu*. Prohlížeč stáhne archiv
(`GET /api/admin/backup`). Vhodné pro jednorázové stažení, např. před aktualizací.

## 2. Záloha příkazem

```sh
docker exec giftkeeper /app/giftkeeper backup --output /data/backups/giftkeeper-$(date -u +%Y%m%dT%H%M%SZ).tar.gz
docker cp giftkeeper:/data/backups/giftkeeper-<čas>.tar.gz ./backups/
```

Archiv zůstává ve svazku v `/data/backups/`. Obraz je distroless a neobsahuje shell ani `rm`, takže ho z kontejneru
nesmažete přes `docker exec`; k tomu slouží skript níže.

## 3. Pravidelná záloha z cronu na hostiteli

`scripts/backup.sh` provede vše za vás: vytvoří archiv v kontejneru, zkopíruje ho na hostitele do `${BACKUP_DIR:-./backups}`
(oprávnění 600), ověří, že je čitelný, smaže ho ze svazku a na hostiteli ponechá posledních `${KEEP:-14}` archivů.

```sh
BACKUP_DIR=/srv/backups/giftkeeper KEEP=30 /opt/giftkeeper/scripts/backup.sh
```

Příklad pro cron (každou noc v 2:30):

```cron
30 2 * * * BACKUP_DIR=/srv/backups/giftkeeper /opt/giftkeeper/scripts/backup.sh >>/var/log/giftkeeper-backup.log 2>&1
```

Proměnné: `CONTAINER` (výchozí `giftkeeper`), `BACKUP_DIR`, `KEEP`, `CLEANUP_IMAGE` (výchozí `busybox:stable`, krátkodobě
spuštěný kontejner, který smaže archiv ze svazku; selže-li, skript to ohlásí a archiv zůstane ve svazku).
Skript využívá jen `bash`, `docker` a `tar` a funguje na Linuxu i macOS.

Hostitelskou složku s archivy ještě zkopírujte mimo server (rsync, restic, rclone…): záloha na stejném disku
nechrání před jeho selháním. Uložte ji šifrovaně.

## Obnova

**Obnova přepíše současná data.** Před ní si pro jistotu zálohujte aktuální stav (skript `restore.sh` to zkusí sám, viz níže).

### A. Skriptem (doporučeno)

```sh
scripts/restore.sh backups/giftkeeper-20261220T023000Z.tar.gz
```

Skript se zeptá na potvrzení (přeskočíte `--yes`), zastaví kontejner (přes `docker compose`, popřípadě `docker stop`),
spustí jednorázový kontejner téhož image s připojeným svazkem a archivem jen pro čtení
(`/app/giftkeeper restore /restore/<soubor>`), potom kontejner znovu spustí. Před přepsáním se pokusí uložit
stávající stav do svazku jako `/data/backups/pre-restore-<čas>.tar.gz`.

Proměnné: `CONTAINER` (výchozí `giftkeeper`), `COMPOSE_FILE` (výchozí `compose.yaml` v repozitáři; prázdná
hodnota = jen `docker stop/start`, vhodné pro stack z Portaineru).

### B. Ručně příkazem

Server musí být zastavený:

```sh
docker compose stop
docker run --rm --network none --read-only --tmpfs /tmp --user 65532:65532 \
  -v giftkeeper_giftkeeper-data:/data -v "$PWD/backups":/restore:ro \
  --entrypoint /app/giftkeeper giftkeeper:local restore /restore/giftkeeper-20261220T023000Z.tar.gz
docker compose start
```

U produkčního stacku nahraďte název image (`ghcr.io/<vlastník>/giftkeeper:<verze>`) a svazek podle `docker volume ls`.

### C. V aplikaci

Správce: *Nastavení → Záloha a obnova (správce) → Nahrát zálohu k obnovení*. Server archiv zkontroluje (manifest, kontrola
integrity SQLite, verze schématu) a připraví ho jako `/data/restore/pending.tar.gz` (odpověď `202 {"staged": true}`).
Obnova se **provede při dalším startu**, takže kontejner restartujte:

```sh
docker restart giftkeeper
```

## Ověření obnovy (testujte ji!)

Záloha, kterou jste nikdy neobnovili, je jen naděje. Vyzkoušejte obnovu do **oddělené** instance, vaše data se nedotknou:

```sh
docker volume create gk-restore-test
docker run --rm --network none --read-only --tmpfs /tmp --user 65532:65532 \
  -v gk-restore-test:/data -v "$PWD/backups":/restore:ro \
  --entrypoint /app/giftkeeper giftkeeper:local restore /restore/<archiv>.tar.gz
docker run --rm --read-only --tmpfs /tmp -p 127.0.0.1:18788:8080 \
  -e GIFTKEEPER_COOKIE_SECURE=false -v gk-restore-test:/data giftkeeper:local
# v prohlížeči http://127.0.0.1:18788, přihlášení původními údaji, kontrola dat; potom Ctrl+C a:
docker volume rm gk-restore-test
```

## Co zálohovat navíc

Konfiguraci (proměnné stacku, `.env`) a Caddyfile či jiné nastavení proxy. Tajemství (např. `GIFTKEEPER_SETUP_TOKEN`)
do archivu nepatří a nejsou v něm.
