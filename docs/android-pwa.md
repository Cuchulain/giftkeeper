**Česky** · [English](android-pwa.en.md)

# GiftKeeper na Androidu (PWA)

GiftKeeper je progresivní webová aplikace: v Chrome ji můžete nainstalovat na plochu, chová se jako běžná
aplikace, funguje i bez připojení a přijímá sdílené odkazy z jiných aplikací.

## Požadavky

- Aplikace musí být dostupná přes **HTTPS** (viz [reverse-proxy.md](reverse-proxy.md)); jen na `localhost` výjimka platí.
  Po obyčejném HTTP v místní síti PWA nainstalovat nelze.
- Chrome (nebo jiný prohlížeč na Chromiu) na Androidu. Sdílení z jiných aplikací (Web Share Target) vyžaduje nainstalovanou aplikaci.

## Instalace z Chrome

1. Otevřete adresu aplikace v Chrome a přihlaste se.
2. Menu ⋮ → **Instalovat aplikaci** (někdy **Přidat na plochu**), potvrďte.
3. Ikona GiftKeeper se objeví na ploše a v seznamu aplikací; otevírá se na celou obrazovku bez adresního řádku.

Nabídka se nemusí zobrazit hned; Chrome ji ukáže až po chvíli používání stránky.

## Sdílení do aplikace (nápady na dárky)

Po instalaci se GiftKeeper objeví v systémové nabídce **Sdílet**.

1. V prohlížeči nebo v aplikaci obchodu otevřete produkt a zvolte *Sdílet* → **GiftKeeper**.
2. GiftKeeper se otevře na obrazovce sdílení (`/share`), z přijatého názvu a textu vybere první odkaz
   a nabídne uložení jako nápad na dárek. Doplňte, komu je dárek určen, a uložte.
3. Nápad zůstane viditelný jen vám, pokud nezměníte jeho viditelnost.

Když se položka ve výběru sdílení neukáže, aplikaci odinstalujte a nainstalujte znovu (Chrome si manifest
s cílem pro sdílení načítá při instalaci). Odkaz lze vždy vložit i ručně do nového nápadu.

## Offline režim

- Po prvním načtení se uloží aplikační kostra (HTML, skripty, styly, ikony) a aplikace se otevře bez internetu.
- Data vašeho účtu se ukládají v zařízení (IndexedDB). Offline je můžete prohlížet i upravovat.
- Změny se ukládají do fronty a odešlou se při nejbližší synchronizaci: při startu aplikace, po obnovení připojení,
  po návratu do aplikace, přibližně každou minutu při otevřeném okně a po ručním stisknutí tlačítka synchronizace.
  Neodeslané změny se nikdy potichu nepřepíšou; pokud mezitím někdo upravil totéž pole, zobrazí se dialog konfliktu.
- Přehledy (dashboard, sezónní přehled, statistiky) se počítají na serveru kvůli ochraně překvapení; offline uvidíte
  jejich poslední stažený stav.
- Odpovědi API (`/api/*`) service worker nikdy neukládá. Fotografie závisí na běžné mezipaměti prohlížeče, offline
  se proto nemusí zobrazit.

## Aktualizace

Nová verze aplikace se stáhne na pozadí a použije při dalším otevření (nebo po obnovení stránky).
Po aktualizaci serveru proto stačí aplikaci zavřít a znovu otevřít. Pokud se zdá, že běží stará verze, zavřete ji
ve správci posledních aplikací a otevřete znovu.

## Odebrání dat a aplikace

- **Odhlášení** v aplikaci smaže lokální data daného účtu (IndexedDB), uložené přehledy a mezipaměť dat.
  Neodeslané změny by se tím ztratily – nejdřív proveďte synchronizaci. Používáte-li sdílený telefon, vždy se odhlaste.
- **Odinstalace**: dlouhé podržení ikony → *Odinstalovat* (nebo Nastavení Androidu → Aplikace → GiftKeeper).
- Zbytek lokálních dat smažete v Chrome: Nastavení → Nastavení webu → Všechna data a oprávnění webu →
  adresa aplikace → *Vymazat*.
- Data na serveru tím zůstanou; mažou se jen v aplikaci správce.
