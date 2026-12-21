[Česky](user-guide.cs.md) · **English**

# GiftKeeper – user guide

GiftKeeper helps you plan gifts for family and friends and keep track of the money. It is a private application
on your own server: nobody outside can see into it, and family members do not see the gifts intended for them.

The menu item names below match the English interface. The language (Czech / English) and the light or dark
theme are chosen per user in Settings (Appearance and language). The first-run setup screen offers Čeština/English;
before you sign in, the app follows the browser language, and the login screen has a Čeština/English switch.

## Signing in and first steps

- An administrator creates your account; there is no self-registration. Remember your password (at least 10 characters);
  after your first sign-in you can change it in Settings.
- Main menu: **Dashboard**, **Events**, **Gifts**, **People**, **Ideas**, **Statistics**, **Archive**, **Settings**.
  On mobile, the five most important items are at the bottom along with a **More** button; the floating button adds a new gift.
- The administrator setting up the application should proceed as follows: add people → link accounts to them → create
  an event (e.g. Yule) and assign recipients → start adding gifts.

## People and groups

A **person** is someone you give gifts to (they do not need an account). You can store a name and nickname, a photo or avatar color,
date of birth and name day, group, interests, favorite colors, clothing and shoe sizes, notes, and a default budget.
A date of birth without a year is stored as day and month.

**Groups** (Family, Friends, Other, and your own) sort people and are used for filtering.
A person you no longer need can be archived (you will find them in the **Archive**); their gifts and history stay.

A person's detail shows gifts by year and totals. For shared gifts, the person's share counts toward their total.

### Linking an account to a person

An administrator can set which person a user is (e.g. "Jana" is the user Jana). This tells the application that Jana is
the **recipient** of gifts meant for herself, and hides them from her (see Privacy). For their own person, users also do not see the budgets others plan for them.

## Events, templates and seasons

An **event** is an occasion with a date: Yule, Christmas, a birthday, a name day, an anniversary, or a custom one. When creating one, you pick a template
that pre-fills the icon, color and name.

- **Yule**: the date is calculated astronomically as the winter solstice in the Europe/Prague time zone (usually December 21 or 22).
  You can edit it at any time.
- **Christmas** (December 24), **birthday** and **name day** (of a person), **anniversary** and **custom** event.
- An event has **recipients** (people), each with an optional budget, plus an overall event budget and notes.
- **Cloning from last year**: on an event, choose the copy action (Copy to next year) and a new year. The name, kind, icon, color, budget,
  notes and recipients with their budgets are copied; **gifts are not copied**. The date is recalculated (for Yule, to the solstice of that year).
- Event status: Active, Completed, Archived.

A **season** (e.g. "Christmas 2026") groups events and has its own budget. You can find the list of seasons under **Events → Seasons tab**.

### Season overview

A season's detail is a **people × events** table. Each cell shows whether the person belongs to the event, how many gifts are done
out of how many, how much is planned to be spent, and the budget. Cell states:

| State | Meaning |
|---|---|
| Not assigned | the person does not belong to the event and has no visible gift for it |
| No gift | the person is a recipient, but a gift is missing |
| In progress | there are gifts, but not all are wrapped or given |
| Done | all gifts are wrapped or given |
| Your person | your own person (only gifts you are allowed to see are counted) |

On the **Dashboard** (the start screen) you will see the nearest events with a countdown in days, how much is left to buy, orders
on the way, **overdue deliveries**, gifts to wrap and ready to give, people without a gift, and over-budget warnings.

## Gifts

A gift has a title, recipient (one or more), event, category, priority (Low, Normal, High), description, store,
link, photo, prices, dates, an order number and a shipment tracking link, a hiding place, and your own private
note. You can **move a gift to another event** without losing data.

### Gift statuses

`Idea → Selected → Ordered → Shipping → Delivered → Wrapped → Given`, plus the side statuses **Cancelled** and **Returned**.
Every status change is written to the gift's **history** (who and when). The views by status show what is left to buy,
deliver, wrap and give.

### Money and payment status

- **Estimated price** and **actual price**; the actual price is used, and if it is missing, the estimate. Add **shipping** to that.
- **Payment**: Unpaid, Paid, Refunded. For a refund you also record the **refunded amount** (it cannot exceed the amount paid).
- The summaries distinguish: **Planned** (Idea, Selected), **Committed** (Ordered through Given), **Paid**, **Refunded**
  and **Expected spending** (planned + committed; for cancelled and returned gifts only the money that actually went out).
- Amounts are entered like `129,50` (or `129.50`) and stored in whole hundredths (hellers for CZK); nothing is ever
  lost to rounding. The administrator chooses the currency for the whole app in **Settings → Backup and restore
  (administrator) → Server** (default CZK; currencies with two minor digits are offered). Changing the currency does not
  convert existing amounts, it only relabels them.
- Ideas without an event do not count toward event, season or year totals. A gift belongs to the year of its event.

### Shared gifts and price splitting

You can assign one gift to **several recipients**, e.g. a shared gift for two sisters. It is counted once in event, season and year
totals. The shares for individual people (for personal totals and statistics) are divided:

- **equally**, or
- **manually** – you enter an amount for each person; the weights are taken from the split, and the remainder is distributed so that the sum always matches
  the original amount. If all manual amounts are zero, the split is equal.

### Search and filters

The **Gifts** list can be searched (title, description, store, category, your private notes, recipient names)
and filtered by year, season, event, person, group, status, priority, price, and by the quick filters
*Unpaid*, *Not wrapped*, *Not delivered* and *Ideas*. You can sort by, for example, price, status, priority or expected delivery.

## Ideas and sharing from Android

The **Ideas** page collects gifts in the *Idea* status – for example things that occur to you during the year, still without an event.
On Android, once the app is installed, you can share a link from the browser or from a store straight into GiftKeeper and save it
as an idea ([android-pwa.en.md](android-pwa.en.md)). From the **Ideas** page you can later assign it to an event and a recipient.

## Privacy and protecting surprises

Every gift has a visibility:

| Visibility | Who sees the gift |
|---|---|
| **Private** | only its creator |
| **Shared** | all users, **except the gift's recipients** |
| **Selected users** | the creator and the people it is explicitly shared with |

Principles you can rely on:

- **The recipient does not see the gift.** A user whose account is linked to the recipient person does not see the gift through general sharing; they see
  it only as its creator or when someone explicitly shares it with them.
- A hidden gift is not revealed even indirectly: it is not counted in counts, totals, overviews, statistics, budgets, history,
  photos, exports or search. Trying to open it ends the same way as for a nonexistent gift.
- The application administrator has no extra access to other people's hidden gifts in the application. **Caution:** whoever administers the
  server or database itself can technically read everything (the data is not end-to-end encrypted), see [SECURITY.en.md](../SECURITY.en.md).
- The **Private note** field is visible only to the gift's creator. The budgets others plan for you (the default budget of your person
  and the budget on an event recipient) are hidden from you.
- Only the creator can change a gift's visibility, sharing, private note, and delete it. Others who can see the gift
  (e.g. someone who shares it with you) can edit the remaining fields, such as status or wrapping.
- Be careful outside the application: printouts and a shared screen can give a surprise away.

## Budgets and statistics

You can set a budget on a person (default), on a recipient within an event, on an event, a season, and a whole year. The overview shows
how much is left and whether the budget is exceeded (the **expected** amount is compared).

**Statistics** show a year-over-year comparison and a breakdown by category, person, status and month for the selected year.
All calculations include only gifts you are allowed to see.

## Offline and sync conflicts

The application stores data on the device and works without a connection; changes are sent once the connection returns.
You can see the sync status in the interface and start a sync manually (Sync now). If you edit the same field that someone else
changed in the meantime, the application overwrites nothing silently and shows a **conflict dialog** (Change conflicts): for each field you see
"My value" and "Their value" and decide. More details in [android-pwa.en.md](android-pwa.en.md).

## Export, import and printing

In **Settings → Data and export**:

- **CSV** (semicolon, UTF-8 with BOM encoding, opens in Czech Excel) – the gift list according to the current filter,
  only gifts you are allowed to see (Export gifts (CSV)).
- **JSON** – export of the entire visible database (Export data (JSON)) and **import** of JSON (Import data (JSON); creates missing records; changes existing ones only
  if the import is newer and you are allowed to edit them).
- **Printing**: a printable gift overview and a shopping list (`/print/gifts`, `/print/shopping`).

In **Settings** the administrator additionally has the Users and Backup and restore (administrator) sections ([backup-restore.en.md](backup-restore.en.md)).

## Keyboard shortcuts

Shortcuts do not work while typing in a form field or with the Ctrl, Cmd or Alt keys.

| Key | Action |
|---|---|
| `n` | new gift |
| `/` | go to gift search |
| `g` then `d` | Dashboard |
| `g` then `e` | Events |
| `g` then `g` | Gifts |
| `g` then `p` | People |
| `g` then `i` | Ideas |
| `g` then `s` | Statistics |
| `?` | shortcut help |
| `Esc` | closes a dialog or menu; otherwise closes the side panel with the detail |

Press the second key after `g` within 1.5 seconds.
