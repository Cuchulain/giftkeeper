**Česky** · [English](SECURITY.en.md)

# Bezpečnost

## Hlášení zranitelností

Zranitelnost prosím **nehlaste veřejným issue**. Použijte soukromé hlášení v repozitáři
(GitHub: *Security → Report a vulnerability*) nebo kontaktujte správce repozitáře přímo.
Uveďte verzi (`GET /api/health` vrací `version`), postup reprodukce a dopad. Potvrdíme přijetí,
zranitelnost opravíme a před zveřejněním se s vámi domluvíme na termínu. Podporovaná je vždy poslední vydaná verze.

## Bezpečnostní model

GiftKeeper je určen pro malou skupinu důvěřujících si lidí (rodina). Cílem je:
1. aby se k datům nedostal nikdo cizí,
2. aby člen rodiny omylem nebo zvědavostí neprozradil překvapení,
3. aby chyba v jedné části nezpůsobila únik jinde (objektové kontroly, zpevněný kontejner).

### Účty a relace

- Hesla se ukládají jako **Argon2id** (výchozí parametry knihovny `argon2`). Délka 10–256 znaků.
  Žádné výchozí heslo neexistuje, veřejná registrace neexistuje; účty zakládá správce.
- Session token má 256 bitů náhodnosti, v prohlížeči je v cookie `gk_session`
  (`HttpOnly`, `SameSite=Lax`, `Secure` při `GIFTKEEPER_COOKIE_SECURE=true`, což je výchozí). V databázi je
  uložen pouze SHA-256 otisk tokenu. Platnost je posuvná (`GIFTKEEPER_SESSION_TTL_DAYS`, výchozí 30 dní).
  Změna hesla nebo zakázání účtu ostatní relace uživatele ruší.
- **CSRF**: každý zapisující požadavek (kromě založení správce a přihlášení) musí nést hlavičku `X-CSRF-Token`
  vázanou na relaci; navíc se kontroluje `Origin` vůči hostiteli nebo `GIFTKEEPER_PUBLIC_URL`.
- **Omezení hádání hesla**: po 5 neúspěšných přihlášeních za 15 minut (podle IP a uživatelského jména, a podle IP)
  následuje odpověď 429 s rostoucí prodlevou (nejvýše 15 minut). Chybová zpráva se neliší pro neexistujícího
  uživatele a špatné heslo. IP adresa se z `X-Forwarded-For` bere jen při `GIFTKEEPER_TRUST_PROXY=true`;
  zapněte to výhradně tehdy, když je aplikace dostupná jen přes vaši reverzní proxy, jinak si útočník může
  IP adresu podvrhnout a obejít omezení.
- Prvního správce lze založit jen dokud neexistuje žádný uživatel; `GIFTKEEPER_SETUP_TOKEN` toto okno zamyká
  tajným řetězcem (doporučeno na všem, co je dostupné z internetu).

### Hlavičky a CSP

Všechny odpovědi nesou:

```
Content-Security-Policy: default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline';
  img-src 'self' data: blob:; connect-src 'self'; font-src 'self'; manifest-src 'self'; worker-src 'self';
  object-src 'none'; base-uri 'self'; form-action 'self'; frame-ancestors 'none'
X-Content-Type-Options: nosniff
X-Frame-Options: DENY
Referrer-Policy: same-origin
Permissions-Policy: camera=(), microphone=(), geolocation=()
```

`/api/*` má navíc `Cache-Control: no-store`. Aplikace nepoužívá inline skripty, externí skripty, fonty ani CDN,
takže `script-src 'self'` zůstává přísné (to je ochrana proti XSS, která na stylech nezáleží).

**Proč `style-src 'unsafe-inline'`:** rozhraní nastavuje styly přímo na prvcích (`style="…"`)
například barvy osob a událostí zvolené uživatelem, šířky ukazatelů rozpočtu nebo přechody komponent. Atributy `style`
nelze v CSP povolit jinak než `'unsafe-inline'` (nonce a hash na ně nefungují). Riziko je omezené: inline styly
neumožňují spouštět kód; skripty zůstávají zakázané.

### Nahrávání fotografií

Typ souboru se zjišťuje z magických bajtů (JPEG, PNG, WebP), ne z názvu ani `Content-Type`. Server obrázek
dekóduje, použije orientaci z EXIF, zmenší na nejvýše 1600 px a **znovu zakóduje jako JPEG** – metadata
včetně EXIF a GPS tím zmizí. Obrázek s více než 40 megapixely nebo nad `GIFTKEEPER_MAX_UPLOAD_MB` je odmítnut.
Soubory leží v `/data/photos/`, nikdy ve složce se statickými soubory.

### Objektová oprávnění

Každý záznam se kontroluje samostatně, nejen na úrovni endpointu. Viditelnost dárků počítá jediné místo
v kódu (`backend/src/privacy.rs`) a používají ho všechny výpisy, vyhledávání, přehledy, statistiky, rozpočty,
fotografie, historie, exporty i synchronizace. Skrytý dárek odpovídá `404` (ne `403`), takže jeho existence
se neprozradí. Role správce nedává přístup k cizím skrytým dárkům. SQL dotazy jsou parametrizované;
dynamické části (názvy sloupců, řazení) pocházejí jen z whitelistů. Logy neobsahují hesla, tokeny, cookies,
názvy dárků ani obsah poznámek.

### Kontejner

Obraz je postaven na distroless (bez shellu a správce balíčků), běží jako uživatel 65532, doporučené
nasazení používá read-only kořenový souborový systém, `tmpfs` pro `/tmp`, `cap_drop: ALL` a
`no-new-privileges`. Zapisuje se jen do svazku `/data`.

## Hranice soukromí – co aplikace neumí zaručit

**Ochrana překvapení vynucuje aplikace, ne šifrování.** Data **nejsou šifrována end-to-end**.

- Kdo má přístup k serveru, k databázi nebo ke svazku `/data` (správce serveru, kdokoli s právem `docker exec`,
  přístupem do Portaineru či k souboru zálohy), **přečte všechno včetně dárků skrytých před obdarovanými**
  a soukromých poznámek. Pokud je správcem serveru i obdarovaný, překvapení není chráněno.
- Role „správce“ v aplikaci nic navíc k cizím dárkům nedává, ale člověk, který aplikaci spravuje na serveru, ano.
- **Zálohy obsahují vše** (databázi i fotografie) – chraňte je jako heslo, nejlépe je šifrujte
  (např. `age`, `gpg`, šifrovaný disk) a nenechávejte je ve sdílených složkách.
- Obdarovaný, který je zároveň přihlášený uživatel, nesmí uvidět dárek ani nepřímo. Pozor ale na to, co
  obdarovaného prozradí mimo aplikaci: sdílená obrazovka, tištěný přehled, otisk v historii prohlížeče
  nebo synchronizovaná lokální data na sdíleném zařízení (po odhlášení se lokální data účtu mažou).

## Doporučení pro provoz

- Provozujte výhradně přes HTTPS (Caddy, Traefik, nginx, Tailscale), nechte `GIFTKEEPER_COOKIE_SECURE=true`.
- Nastavte `GIFTKEEPER_PUBLIC_URL` a `GIFTKEEPER_SETUP_TOKEN`; `GIFTKEEPER_TRUST_PROXY=true` jen za proxy.
- Nepublikujte port 8080 do internetu bez proxy; pro soukromé použití zvažte soukromou síť (VPN) (Tailscale/Headscale).
- Pravidelně zálohujte (`scripts/backup.sh`) a obnovu si vyzkoušejte, viz [docs/backup-restore.md](docs/backup-restore.md).
- Aktualizujte na nové verze image; sledujte [CHANGELOG.md](CHANGELOG.md).
- Používejte unikátní hesla a po odchodu člena rodiny jeho účet zakažte.
