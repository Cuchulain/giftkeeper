**Česky** · [English](user-guide.en.md)

# GiftKeeper – uživatelská příručka

GiftKeeper vám pomáhá naplánovat dárky pro rodinu a přátele a uhlídat peníze. Je to soukromá aplikace
na vašem vlastním serveru: nikdo cizí do ní nevidí a členové rodiny nevidí dárky, které jsou pro ně určeny.

Názvy položek v menu níže odpovídají českému rozhraní. Jazyk (čeština / angličtina) a světlý či tmavý
vzhled volí každý uživatel v Nastavení (Vzhled a jazyk). Obrazovka pro založení prvního účtu nabízí Čeština/English;
před přihlášením se aplikace řídí jazykem prohlížeče a na přihlašovací obrazovce je přepínač Čeština/English.

## Přihlášení a první kroky

- Účet vám vytvoří správce; samoregistrace neexistuje. Zapamatujte si heslo (alespoň 10 znaků) a po prvním
  přihlášení ho můžete změnit v Nastavení.
- Hlavní menu: **Přehled**, **Události**, **Dárky**, **Osoby**, **Nápady**, **Statistiky**, **Archiv**, **Nastavení**.
  Na mobilu je dole pět nejdůležitějších položek a tlačítko **Více**; plovoucí tlačítko přidá nový dárek.
- Správce, který aplikaci zakládá, doporučeně postupuje takto: přidat osoby → propojit s nimi účty → vytvořit
  událost (např. Yule) a přiřadit příjemce → začít přidávat dárky.

## Osoby a skupiny

**Osoba** je ten, komu dárky dáváte (nemusí mít účet). Uložit lze jméno a přezdívku, fotografii nebo barvu avataru,
datum narození a svátek, skupinu, zájmy, oblíbené barvy, velikosti oblečení a bot, poznámky a výchozí rozpočet.
Datum narození bez roku se ukládá jako den a měsíc.

**Skupiny** (Rodina, Přátelé, Ostatní a vaše vlastní) osoby třídí a slouží k filtrování.
Osobu, kterou už nepotřebujete, můžete archivovat (najdete ji v **Archivu**), dárky a historie zůstanou.

Detail osoby ukazuje dárky po letech a součty. U společných dárků se do součtu osoby počítá její podíl.

### Propojení účtu s osobou

Správce může u uživatele nastavit, kterou osobou je (např. „Jana“ je uživatelka Jana). Tím aplikace pozná, že Jana je
**příjemcem** dárků pro sebe, a skryje jí je (viz Soukromí). U své vlastní osoby také nevidí rozpočty, které na ni ostatní plánují.

## Události, šablony a sezóny

**Událost** je příležitost s datem: Yule, Vánoce, narozeniny, svátek, výročí nebo vlastní. Při vytváření vyberete šablonu,
která předvyplní ikonu, barvu a název.

- **Yule**: datum se spočítá astronomicky jako zimní slunovrat v časovém pásmu Europe/Prague (obvykle 21. nebo 22. prosince).
  Můžete ho kdykoli upravit.
- **Vánoce** (24. 12.), **narozeniny** a **svátek** (u osoby), **výročí** a **vlastní** událost.
- Událost má **příjemce** (osoby) a pro každého volitelný rozpočet, dále celkový rozpočet události a poznámky.
- **Klonování z minulého roku**: u události zvolte klonování a nový rok. Zkopíruje se název, typ, ikona, barva, rozpočet,
  poznámky a příjemci s rozpočty; **dárky se nekopírují**. Datum se přepočítá (u Yule na slunovrat daného roku).
- Stav události: aktivní, dokončená, archivovaná.

**Sezóna** (např. „Vánoce 2026“) sdružuje události a má vlastní rozpočet. Seznam sezón najdete v **Události → záložka Sezóny**.

### Sezónní přehled

Detail sezóny je tabulka **osoby × události**. Každá buňka ukáže, zda osoba k události patří, kolik dárků je hotových
z kolika, kolik se plánuje utratit a rozpočet. Stavy buněk:

| Stav | Význam |
|---|---|
| nepřiřazeno | osoba k události nepatří a nemá k ní žádný viditelný dárek |
| bez dárků | osoba je příjemcem, ale dárek chybí |
| rozpracováno | dárky jsou, ale ne všechny zabalené nebo předané |
| hotovo | všechny dárky jsou zabalené nebo předané |
| já | vaše vlastní osoba (počítají se jen dárky, které smíte vidět) |

Na **Přehledu** (úvodní obrazovce) uvidíte nejbližší události s odpočtem dní, kolik zbývá koupit, objednávky
na cestě, **zpožděné zásilky**, dárky k zabalení a připravené k předání, osoby bez dárku a upozornění na překročený rozpočet.

## Dárky

Dárek má název, příjemce (jednoho i více), událost, kategorii, prioritu (nízká, běžná, vysoká), popis, obchod,
odkaz, fotografii, ceny, termíny, číslo objednávky a odkaz na sledování zásilky, místo ukrytí a vlastní soukromou
poznámku. Dárek můžete bez ztráty dat **přesunout do jiné události**.

### Stavy dárku

`nápad → vybráno → objednáno → na cestě → doručeno → zabaleno → předáno`, a vedlejší stavy **zrušeno** a **vráceno**.
Každá změna stavu se zapíše do **historie** dárku (kdo a kdy). Přehledy podle stavu ukazují, co zbývá koupit,
doručit, zabalit a předat.

### Peníze a stav platby

- **Odhad ceny** a **skutečná cena**; počítá se skutečná cena, a pokud chybí, odhad. K tomu přičtěte **poštovné**.
- **Stav platby**: nezaplaceno, zaplaceno, vráceno. U vrácení evidujete i **vrácenou částku** (nemůže být vyšší než zaplacená).
- Souhrny rozlišují: **plánováno** (nápad, vybráno), **závazně** (objednáno až předáno), **zaplaceno**, **vráceno**
  a **očekáváno** (plánováno + závazné; u zrušených a vrácených jen peníze, které opravdu odešly).
- Částky se zadávají jako `129,50` (nebo `129.50`) a ukládají se v celých setinách (u korun v haléřích); nikdy se
  neztrácí zaokrouhlením. Měnu celé aplikace volí správce v **Nastavení → Záloha a obnova (správce) → Server**
  (výchozí CZK; nabízí měny se dvěma desetinnými místy). Změna měny existující částky nepřepočítá, jen je přeznačí.
- Nápady bez události se do součtů události, sezóny ani roku nepočítají. Dárek patří do roku své události.

### Společné dárky a rozdělení ceny

Jeden dárek můžete určit **více příjemcům**, např. společný dárek pro dvě sestry. V součtech události, sezóny i roku se
počítá jednou. Podíly na jednotlivé osoby (pro osobní součty a statistiky) se dělí:

- **rovným dílem**, nebo
- **ručně** – zadáte částku pro každého; z rozdělení se použijí váhy a zbytek se rozdělí tak, aby součet vždy souhlasil
  s původní částkou. Když jsou všechny ruční částky nula, rozdělí se rovným dílem.

### Hledání a filtry

Seznam **Dárky** lze prohledávat (název, popis, obchod, kategorie, vaše soukromé poznámky, jména příjemců)
a filtrovat podle roku, sezóny, události, osoby, skupiny, stavu, priority, ceny, a rychlými filtry
*nezaplacené*, *nezabalené*, *nedoručené* a *nápady*. Řadit lze např. podle ceny, stavu, priority nebo termínu doručení.

## Nápady a sdílení z Androidu

Stránka **Nápady** shromažďuje dárky ve stavu *nápad* – např. věci, které vás napadnou během roku, ještě bez události.
Na Androidu můžete po instalaci aplikace sdílet odkaz z prohlížeče nebo z obchodu přímo do GiftKeeperu a uložit ho
jako nápad ([android-pwa.md](android-pwa.md)). Ze stránky **Nápady** je později přiřadíte k události a příjemci.

## Soukromí a ochrana překvapení

Každý dárek má viditelnost:

| Viditelnost | Kdo dárek vidí |
|---|---|
| **soukromý** | jen jeho zakladatel |
| **sdílený** | všichni uživatelé, **kromě příjemců dárku** |
| **vybraní** | zakladatel a lidé, se kterými ho výslovně sdílí |

Zásady, na které se můžete spolehnout:

- **Příjemce dárek nevidí.** Uživatel, jehož účet je propojený s osobou-příjemcem, dárek neuvidí přes obecné sdílení; vidí ho
  jen jako jeho zakladatel nebo když mu ho někdo výslovně nasdílí.
- Skrytý dárek se neprozradí ani nepřímo: nezapočítá se do počtů, součtů, přehledů, statistik, rozpočtů, historie,
  fotografií, exportů a vyhledávání. Pokus o jeho otevření skončí stejně jako u neexistujícího dárku.
- Správce aplikace nemá k cizím skrytým dárkům v aplikaci žádný přístup navíc. **Pozor:** ten, kdo spravuje samotný
  server nebo databázi, technicky přečte všechno (data nejsou šifrována end-to-end), viz [SECURITY.md](../SECURITY.md).
- Pole **soukromá poznámka** vidí jen zakladatel dárku. Rozpočty, které na vás ostatní plánují (výchozí rozpočet vaší osoby
  a rozpočet u příjemce události), jsou před vámi skryté.
- Viditelnost, sdílení, soukromou poznámku a smazání dárku může měnit jen jeho zakladatel. Ostatní, kdo dárek vidí
  (např. kdo ho s vámi sdílí), mohou upravovat zbylá pole, třeba stav nebo zabalení.
- Pozor mimo aplikaci: tištěné přehledy a sdílená obrazovka mohou překvapení prozradit.

## Rozpočty a statistiky

Rozpočet můžete zadat u osoby (výchozí), u příjemce v události, u události, sezóny a celého roku. Přehled ukáže,
kolik zbývá a zda je rozpočet překročen (porovnává se **očekávaná** částka).

**Statistiky** ukážou meziroční porovnání, rozpad podle kategorií, osob, stavů a měsíců pro vybraný rok.
Všechny výpočty zahrnují jen dárky, které smíte vidět.

## Offline a konflikty při synchronizaci

Aplikace ukládá data v zařízení a funguje i bez připojení; změny se odešlou po obnovení spojení.
Stav synchronizace vidíte v rozhraní a můžete ji spustit ručně. Pokud byste upravili stejné pole, které mezitím
změnil někdo jiný, aplikace nic nepřepíše potichu a zobrazí **dialog konfliktu**: u každého pole vidíte
„svou“ a „jejich“ hodnotu a rozhodnete se. Podrobněji [android-pwa.md](android-pwa.md).

## Export, import a tisk

V **Nastavení → Data a export**:

- **CSV** (středník, kódování UTF-8 s BOM, otevře se v českém Excelu) – seznam dárků podle aktuálního filtru,
  jen dárky, které smíte vidět.
- **JSON** – export celé viditelné databáze a **import** JSON (vytvoří chybějící záznamy; existující změní jen
  když je import novější a smíte je upravit).
- **Tisk**: tisknutelný přehled dárků a nákupní seznam (`/print/gifts`, `/print/shopping`).

Správce má v **Nastavení** navíc sekce Uživatelé a Záloha a obnova (správce) ([backup-restore.md](backup-restore.md)).

## Klávesové zkratky

Zkratky nefungují při psaní do pole formuláře ani s klávesami Ctrl, Cmd nebo Alt.

| Klávesa | Akce |
|---|---|
| `n` | nový dárek |
| `/` | přejít na hledání dárků |
| `g` pak `d` | Přehled |
| `g` pak `e` | Události |
| `g` pak `g` | Dárky |
| `g` pak `p` | Osoby |
| `g` pak `i` | Nápady |
| `g` pak `s` | Statistiky |
| `?` | nápověda ke zkratkám |
| `Esc` | zavře dialog či nabídku; jinak zavře postranní panel s detailem |

Druhou klávesu po `g` stiskněte do 1,5 sekundy.
