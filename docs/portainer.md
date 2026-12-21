**Česky** · [English](portainer.en.md)

# Nasazení přes Portainer

Produkční stack je v `compose.portainer.yaml`. Používá hotový image z GitHub Container Registry,
nesestavuje nic na serveru a nepublikuje žádný port – provoz přichází přes reverzní proxy na sdílené Docker síti.

## Předpoklady

- Docker host s Portainerem a reverzní proxy (Caddy, Traefik, nginx…), viz [reverse-proxy.md](reverse-proxy.md).
- Externí Docker síť, kterou proxy sdílí s aplikacemi. Na cílovém hostu je to `frontend-proxy`.
  Pokud ještě neexistuje:

  ```sh
  docker network create frontend-proxy
  ```

- Publikovaný image `ghcr.io/<vlastník>/giftkeeper`. Workflow `.github/workflows/docker.yml` ho sestaví pro
  `linux/amd64` i `linux/arm64`. Pokud je balíček v GHCR soukromý, přidejte v Portaineru
  *Registries → Add registry → GitHub Container Registry* s osobním tokenem s oprávněním `read:packages`
  (nebo balíček v GitHubu zveřejněte).

## Vytvoření stacku

*Stacks → Add stack*, a jedna z možností:

1. **Repository** – adresa repozitáře, *Compose path* `compose.portainer.yaml`. Změny v repozitáři lze ručně načíst
   tlačítkem *Pull and redeploy*.
2. **Web editor** – vložte obsah `compose.portainer.yaml`.

Do *Environment variables* zadejte (úplný seznam s popisy je v `.env.example`):

| Proměnná | Význam | Výchozí |
|---|---|---|
| `GHCR_OWNER` | **povinná**: vlastník image v GHCR, malými písmeny | – |
| `GIFTKEEPER_VERSION` | tag image: `0.1.0`, `latest`, `edge` | `edge` |
| `PROXY_NETWORK` | název externí sítě proxy | `frontend-proxy` |
| `GIFTKEEPER_DOMAIN` | hostname pro caddy-docker-proxy label | `darky.rebma.cz` |
| `GIFTKEEPER_PUBLIC_URL` | veřejná adresa pro kontrolu `Origin` | `https://darky.rebma.cz` |
| `GIFTKEEPER_SETUP_TOKEN` | tajný řetězec pro založení prvního účtu | nenastaveno |
| `GIFTKEEPER_TRUST_PROXY` | `true`, pokud je aplikace dostupná jen přes proxy | `true` |
| `GIFTKEEPER_COOKIE_SECURE` | `true` při HTTPS | `true` |
| `GIFTKEEPER_SESSION_TTL_DAYS`, `GIFTKEEPER_MAX_UPLOAD_MB`, `GIFTKEEPER_LOG`, `GIFTKEEPER_LOG_FORMAT` | viz `.env.example` | 30, 10, `info`, `json` |

Pro průběžné nasazování z větve `main` používejte `GIFTKEEPER_VERSION=edge` (výchozí). Pro stabilní release
můžete připnout konkrétní verzi (`GIFTKEEPER_VERSION=0.1.0`). Prázdnou hodnotu `GIFTKEEPER_SETUP_TOKEN`
raději vůbec nezadávejte.

Stack vytvoří kontejner `giftkeeper` a svazek `giftkeeper_giftkeeper-data` (předpona je název stacku
`giftkeeper`; v Portaineru pojmenujte stack stejně, jinak se bude svazek jmenovat jinak).

## První spuštění

1. Nastavte před nasazením `GIFTKEEPER_SETUP_TOKEN` (např. výstup `openssl rand -hex 24`).
2. Otevřete veřejnou adresu aplikace. Formulář pro založení správce vyžaduje uživatelské jméno, jméno, heslo
   (≥ 10 znaků) a **setup token**.
3. Po založení prvního účtu už setup nefunguje; token můžete ze stacku odstranit a stack znovu nasadit.
4. Další uživatele přidává správce v aplikaci.

## Automatické nasazení z GitHubu

Workflow `.github/workflows/docker.yml` po pushi do `main` sestaví multiarch image `ghcr.io/<owner>/giftkeeper:edge`,
publikuje manifest do GHCR a zavolá Portainer webhook uložený v GitHub secretu `PORTAINER_WEBHOOK_URL`.

Postup:

1. V Portaineru vytvořte stack `giftkeeper` z repozitáře, *Compose path* `compose.portainer.yaml`.
2. Nastavte proměnné stacku:
   - `GHCR_OWNER=<lowercase-github-owner>`
   - `GIFTKEEPER_VERSION=edge`
   - `PROXY_NETWORK=frontend-proxy`
   - `GIFTKEEPER_DOMAIN=darky.rebma.cz`
   - `GIFTKEEPER_PUBLIC_URL=https://darky.rebma.cz`
   - `GIFTKEEPER_SETUP_TOKEN=<jednorázový dlouhý token>` (jen do založení prvního účtu)
3. Ve stacku zapněte webhook a zapněte *Re-pull image* (`AutoUpdate.ForcePullImage`). Bez toho webhook
   stack znovu nasadí se starou image, protože tag `edge` se nemění.
4. V GitHubu nastavte repository secret `PORTAINER_WEBHOOK_URL` na URL webhooku.
5. Push do `main` nebo ruční `workflow_dispatch` image sestaví a webhookem vyvolá redeploy.

Repozitář je soukromý, proto Portainer potřebuje ke gitu přihlášení: GitOps source stacku
(*GitOps → Sources*) musí používat sdílený Git credential s tokenem, který má k repozitáři přístup
pro čtení. Image v GHCR je veřejná, takže pro registry žádné přihlášení potřeba není.
URL webhooku nikomu neukazujte, redeploy spustí bez přihlášení. Pokud unikne, vygenerujte ve stacku
nový webhook a aktualizujte secret.

## Ruční aktualizace

1. Udělejte zálohu ([backup-restore.md](backup-restore.md)).
2. Změňte `GIFTKEEPER_VERSION` na novou verzi a použijte *Update the stack* se zapnutým *Re-pull image*.
3. Migrace databáze proběhnou při startu; průběh sledujte v logu kontejneru, stav v Portaineru musí být `healthy`.

## Návrat na starší verzi

Starší verzi aplikace nastavíte stejně, změnou `GIFTKEEPER_VERSION`. Pokud nová verze mezitím provedla databázovou
migraci, **nelze zaručit, že starší verze nové schéma přečte**. Bezpečný návrat proto znamená: zastavit stack,
obnovit zálohu pořízenou před aktualizací (`scripts/restore.sh` nebo [backup-restore.md](backup-restore.md)),
nastavit starší verzi a stack spustit.

## Zálohování ze serveru

`scripts/backup.sh` pracuje s kontejnerem `giftkeeper`, tedy funguje i pro tento stack (cron na hostiteli).
`scripts/restore.sh` pro Portainer spouštějte s `COMPOSE_FILE=` (prázdné), aby kontejner zastavil
a spustil přes `docker stop/start`; v Portaineru pak stack nemusíte nijak upravovat.

## Hardening

Stack už nastavuje `read_only: true`, `tmpfs: /tmp`, `cap_drop: ALL`, `no-new-privileges` a `mem_limit: 256m`.
Port 8080 se nepublikuje; caddy-docker-proxy používá labely `caddy`, `caddy.reverse_proxy` a
`caddy_ingress_network`. Volitelný řádek `127.0.0.1:8787:8080` v souboru je zakomentovaný pro případ,
že proxy běží přímo na hostiteli.
