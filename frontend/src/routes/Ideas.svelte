<script lang="ts">
  import { ExternalLink, Link2, UserPlus } from '@lucide/svelte';
  import { mutate } from '../lib/data.svelte';
  import { intlLocale, t } from '../lib/i18n/index.svelte';
  import { giftTotal } from '../lib/finance';
  import { formatMoney } from '../lib/money';
  import { toast } from '../lib/toast.svelte';
  import type { Gift } from '../lib/types';
  import { personName, view } from '../lib/view.svelte';
  import EmptyState from '../components/EmptyState.svelte';
  import IdeaForm from '../components/IdeaForm.svelte';
  import Modal from '../components/Modal.svelte';
  import PageHeader from '../components/PageHeader.svelte';

  let onlyUnassigned = $state(false);
  let assigning = $state<Gift | null>(null);
  let assignOpen = $state(false);
  let aPerson = $state('');
  let aEvent = $state('');
  let aSelect = $state(false);

  const ideas = $derived(view.gifts.filter((g) => g.status === 'idea').sort((a, b) => (a.created_at < b.created_at ? 1 : -1)));
  const shown = $derived(onlyUnassigned ? ideas.filter((g) => !g.event_id || g.recipients.length === 0) : ideas);

  function openAssign(g: Gift) {
    assigning = g;
    aPerson = g.recipients[0]?.person_id ?? '';
    aEvent = g.event_id ?? view.events.find((e) => e.status === 'active')?.id ?? '';
    aSelect = false;
    assignOpen = true;
  }

  async function assign() {
    const g = assigning;
    if (!g) return;
    await mutate('gift', g.id, {
      recipients: aPerson ? [{ person_id: aPerson, share_amount: null }] : g.recipients,
      event_id: aEvent || null,
      ...(aSelect ? { status: 'selected' as const } : {})
    });
    assignOpen = false;
    toast(t('ideas.assigned'), 'success');
  }

  function safe(u: string | null): string | null {
    return u && /^https?:\/\//i.test(u) ? u : null;
  }
</script>

<PageHeader title={t('nav.ideas')} subtitle={t('ideas.count', { n: ideas.length })} />

<div class="space-y-5">
  <IdeaForm />

  <div class="flex flex-wrap gap-2">
    <button type="button" class="chip" aria-pressed={onlyUnassigned} onclick={() => (onlyUnassigned = !onlyUnassigned)} data-testid="ideas-unassigned-filter">{t('ideas.onlyUnassigned')}</button>
  </div>

  {#if shown.length === 0}
    <EmptyState title={ideas.length === 0 ? t('ideas.empty') : t('ideas.noMatch')} text={ideas.length === 0 ? t('ideas.emptyHint') : undefined} />
  {:else}
    <ul class="m-0 list-none space-y-2 p-0" data-testid="ideas-list">
      {#each shown as g (g.id)}
        <li class="card card-pad flex flex-wrap items-start justify-between gap-3" data-testid="idea-item" data-gift-id={g.id}>
          <div class="min-w-0 flex-1">
            <a href="/gifts/{g.id}" class="text-base font-semibold">{g.title}</a>
            <p class="text-sm text-muted">
              {g.recipients.length ? g.recipients.map((r) => personName(r.person_id)).join(', ') : t('ideas.unassigned')}
              {#if g.event_id}{' · '}{view.events.find((e) => e.id === g.event_id)?.name ?? '…'}{/if}
              {#if giftTotal(g) > 0}{' · '}{formatMoney(giftTotal(g), intlLocale())}{/if}
            </p>
            {#if safe(g.url)}<a href={safe(g.url)} target="_blank" rel="noopener noreferrer" class="inline-flex items-center gap-1 text-sm break-all"><Link2 size={14} aria-hidden="true" />{g.url}<ExternalLink size={12} aria-hidden="true" /></a>{/if}
          </div>
          <div class="flex gap-2">
            <button type="button" class="btn btn-sm" onclick={() => openAssign(g)} data-testid="idea-assign"><UserPlus size={15} aria-hidden="true" />{t('ideas.assign')}</button>
            <a href="/gifts/{g.id}/edit" class="btn btn-sm">{t('common.edit')}</a>
          </div>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<Modal bind:open={assignOpen} title={t('ideas.assignTitle')} testid="idea-assign-dialog">
  {#if assigning}
    <form class="space-y-3" onsubmit={(e) => { e.preventDefault(); void assign(); }}>
      <p class="font-medium">{assigning.title}</p>
      <div>
        <label class="label" for="as-person">{t('gift.recipient')}</label>
        <select id="as-person" class="select" bind:value={aPerson} data-testid="assign-person">
          <option value="">{t('ideas.unassigned')}</option>
          {#each view.activePeople as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
        </select>
      </div>
      <div>
        <label class="label" for="as-event">{t('field.event_id')}</label>
        <select id="as-event" class="select" bind:value={aEvent} data-testid="assign-event">
          <option value="">{t('gift.noEvent')}</option>
          {#each view.events.filter((e) => e.status === 'active') as ev (ev.id)}<option value={ev.id}>{ev.name} ({ev.year})</option>{/each}
        </select>
      </div>
      <label class="flex items-center gap-2"><input type="checkbox" class="size-5" bind:checked={aSelect} />{t('ideas.alsoSelect')}</label>
      <div class="flex justify-end gap-2">
        <button type="button" class="btn" onclick={() => (assignOpen = false)}>{t('common.cancel')}</button>
        <button type="submit" class="btn btn-primary" data-testid="assign-submit">{t('ideas.assign')}</button>
      </div>
    </form>
  {/if}
</Modal>
