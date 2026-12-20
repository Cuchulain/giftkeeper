<script lang="ts">
  import { ArchiveRestore, Archive as ArchiveIcon, Pencil, Plus, X } from '@lucide/svelte';
  import { mutate, store } from '../lib/data.svelte';
  import { formatDate, nextOccurrence, today, turningAge, daysUntil } from '../lib/dates';
  import { addMoney, giftTotal, personMoney, zeroMoney } from '../lib/finance';
  import { intlLocale, t } from '../lib/i18n/index.svelte';
  import { countdownLabel } from '../lib/labels';
  import { formatMoney } from '../lib/money';
  import { toast } from '../lib/toast.svelte';
  import type { Gift, Money } from '../lib/types';
  import { groupLabel, view } from '../lib/view.svelte';
  import Avatar from './Avatar.svelte';
  import Modal from './Modal.svelte';
  import PersonForm from './PersonForm.svelte';
  import StatusMenu from './StatusMenu.svelte';

  let { personId, onclose }: { personId: string; onclose: () => void } = $props();

  const person = $derived(store.person.get(personId));
  const own = $derived(personId === view.myPersonId);
  const group = $derived(person?.group_id ? store.group.get(person.group_id) : undefined);
  const gifts = $derived(view.gifts.filter((g) => g.recipients.some((r) => r.person_id === personId)));

  const byYear = $derived.by(() => {
    const years = new Map<number, Gift[]>();
    const noYear: Gift[] = [];
    for (const g of gifts) {
      const ev = g.event_id ? store.event.get(g.event_id) : undefined;
      if (!ev) noYear.push(g);
      else {
        const l = years.get(ev.year);
        if (l) l.push(g);
        else years.set(ev.year, [g]);
      }
    }
    const rows = [...years.entries()].sort((a, b) => b[0] - a[0]).map(([year, list]) => ({ year, gifts: list, money: personMoney(personId, list) }));
    return { rows, noYear };
  });
  const total: Money = $derived(byYear.rows.reduce((acc, r) => addMoney(acc, r.money), zeroMoney()));

  const nextBirthday = $derived(nextOccurrence(person?.birth_date));
  const nextNameDay = $derived(nextOccurrence(person?.name_day));
  let editing = $state(false);
  const f = (v: number | null) => formatMoney(v, intlLocale());
</script>

{#if !person}
  <div class="card card-pad"><p>{t('people.notFound')}</p><p class="mt-2"><a href="/people">{t('people.backToList')}</a></p></div>
{:else}
  <article class="card card-pad space-y-5" data-testid="person-detail" data-person-id={person.id}>
    <header class="flex items-start gap-4">
      <Avatar {person} size={64} />
      <div class="min-w-0 flex-1">
        <h2 class="text-xl font-semibold break-words" data-testid="person-detail-name">{person.name}</h2>
        {#if person.nickname}<p class="text-muted">„{person.nickname}“</p>{/if}
        <p class="text-sm text-muted">{group ? groupLabel(group) : t('people.noGroup')}{#if own}{' · '}<span class="badge">{t('overview.you')}</span>{/if}{#if person.archived}{' · '}<span class="badge">{t('people.archivedTag')}</span>{/if}</p>
      </div>
      <button type="button" class="btn btn-ghost btn-icon" aria-label={t('common.close')} onclick={onclose}><X size={20} aria-hidden="true" /></button>
    </header>

    <div class="flex flex-wrap gap-2">
      <button type="button" class="btn btn-sm" onclick={() => (editing = true)} data-testid="person-edit"><Pencil size={15} aria-hidden="true" />{t('common.edit')}</button>
      <a href="/gifts/new?person_id={person.id}" class="btn btn-sm btn-primary" data-testid="person-add-gift"><Plus size={15} aria-hidden="true" />{t('gift.new')}</a>
      <button
        type="button"
        class="btn btn-sm"
        data-testid="person-archive"
        onclick={() => mutate('person', person.id, { archived: !person.archived }).then(() => toast(person.archived ? t('people.restored') : t('people.archived'), 'success'))}
      >
        {#if person.archived}<ArchiveRestore size={15} aria-hidden="true" />{t('common.restore')}{:else}<ArchiveIcon size={15} aria-hidden="true" />{t('common.archive')}{/if}
      </button>
    </div>

    <dl class="grid grid-cols-[minmax(7rem,auto)_1fr] gap-x-4 gap-y-2 text-sm">
      {#if person.birth_date}
        <dt class="text-muted">{t('field.birth_date')}</dt>
        <dd>{formatDate(person.birth_date, intlLocale())}{#if nextBirthday}{' '}<span class="text-muted">· {countdownLabel(daysUntil(nextBirthday))}{#if turningAge(person.birth_date)}, {t('people.turning', { age: turningAge(person.birth_date) ?? 0 })}{/if}</span>{/if}</dd>
      {/if}
      {#if person.name_day}
        <dt class="text-muted">{t('field.name_day')}</dt>
        <dd>{formatDate(person.name_day, intlLocale())}{#if nextNameDay}{' '}<span class="text-muted">· {countdownLabel(daysUntil(nextNameDay))}</span>{/if}</dd>
      {/if}
      <dt class="text-muted">{t('field.default_budget')}</dt>
      <dd>{#if own}<span class="text-muted">{t('events.hidden')}</span>{:else}{f(person.default_budget)}{/if}</dd>
      {#if person.interests}<dt class="text-muted">{t('field.interests')}</dt><dd class="whitespace-pre-line">{person.interests}</dd>{/if}
      {#if person.favorite_colors}<dt class="text-muted">{t('field.favorite_colors')}</dt><dd>{person.favorite_colors}</dd>{/if}
      {#if person.clothing_size}<dt class="text-muted">{t('field.clothing_size')}</dt><dd>{person.clothing_size}</dd>{/if}
      {#if person.shoe_size}<dt class="text-muted">{t('field.shoe_size')}</dt><dd>{person.shoe_size}</dd>{/if}
      {#if person.notes}<dt class="text-muted">{t('field.notes')}</dt><dd class="whitespace-pre-line">{person.notes}</dd>{/if}
    </dl>

    <section aria-labelledby="pd-gifts" class="space-y-4">
      <h3 id="pd-gifts" class="text-base font-semibold">{t('people.giftsByYear')}</h3>
      {#if gifts.length === 0}
        <p class="text-sm text-muted">{own ? t('people.ownNoGifts') : t('people.noGifts')}</p>
      {/if}
      {#each byYear.rows as row (row.year)}
        <div data-testid="person-year" data-year={row.year}>
          <h4 class="mb-1 flex items-baseline justify-between text-sm font-semibold"><span>{row.year}</span><span class="num font-normal text-muted">{t('finance.expected')}: {f(row.money.expected)}</span></h4>
          <ul class="m-0 list-none divide-y divide-line p-0">
            {#each row.gifts as g (g.id)}
              <li class="flex flex-wrap items-center justify-between gap-2 py-1.5 text-sm">
                <a href="/gifts/{g.id}" class="font-medium">{g.title}</a>
                <span class="flex items-center gap-2"><StatusMenu gift={g} /><span class="num">{f(giftTotal(g))}</span></span>
              </li>
            {/each}
          </ul>
        </div>
      {/each}
      {#if byYear.noYear.length > 0}
        <div>
          <h4 class="mb-1 text-sm font-semibold">{t('people.ideasNoEvent')}</h4>
          <ul class="m-0 list-none divide-y divide-line p-0">
            {#each byYear.noYear as g (g.id)}
              <li class="flex flex-wrap items-center justify-between gap-2 py-1.5 text-sm"><a href="/gifts/{g.id}" class="font-medium">{g.title}</a><StatusMenu gift={g} /></li>
            {/each}
          </ul>
        </div>
      {/if}
      {#if gifts.length > 0}
        <dl class="grid grid-cols-2 gap-x-4 rounded-xl bg-surface-2 p-3 text-sm sm:grid-cols-4" data-testid="person-totals">
          <div><dt class="text-muted">{t('finance.planned')}</dt><dd class="font-semibold">{f(total.planned)}</dd></div>
          <div><dt class="text-muted">{t('finance.committed')}</dt><dd class="font-semibold">{f(total.committed)}</dd></div>
          <div><dt class="text-muted">{t('finance.netPaid')}</dt><dd class="font-semibold">{f(total.net_paid)}</dd></div>
          <div><dt class="text-muted">{t('finance.expected')}</dt><dd class="font-semibold">{f(total.expected)}</dd></div>
        </dl>
      {/if}
    </section>
  </article>

  <Modal bind:open={editing} title={t('people.edit')} testid="person-edit-dialog" wide>
    {#if editing}<PersonForm personId={person.id} onclose={() => (editing = false)} />{/if}
  </Modal>
{/if}
