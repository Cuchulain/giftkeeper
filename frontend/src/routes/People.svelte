<script lang="ts">
  import { Plus, Search, Settings2 } from '@lucide/svelte';
  import { daysUntil, formatDate, nextOccurrence, currentYear } from '../lib/dates';
  import { intlLocale, t } from '../lib/i18n/index.svelte';
  import { countdownLabel } from '../lib/labels';
  import { navigate } from '../lib/router.svelte';
  import { groupLabel, view } from '../lib/view.svelte';
  import Avatar from '../components/Avatar.svelte';
  import EmptyState from '../components/EmptyState.svelte';
  import GroupsManager from '../components/GroupsManager.svelte';
  import Modal from '../components/Modal.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import PersonDetail from '../components/PersonDetail.svelte';
  import PersonForm from '../components/PersonForm.svelte';
  import SplitView from '../components/SplitView.svelte';

  let { personId }: { personId?: string } = $props();

  let query = $state('');
  let creating = $state(false);
  let managing = $state(false);

  const filtered = $derived(
    view.activePeople.filter((p) => {
      const q = query.trim().toLowerCase();
      return q === '' || p.name.toLowerCase().includes(q) || (p.nickname ?? '').toLowerCase().includes(q);
    })
  );
  const sections = $derived.by(() => {
    const out: { id: string; label: string; people: typeof filtered }[] = [];
    for (const g of view.groups) {
      const list = filtered.filter((p) => p.group_id === g.id);
      if (list.length) out.push({ id: g.id, label: groupLabel(g), people: list });
    }
    const orphans = filtered.filter((p) => !p.group_id || !view.groups.some((g) => g.id === p.group_id));
    if (orphans.length) out.push({ id: 'none', label: t('people.noGroup'), people: orphans });
    return out;
  });

  function giftCount(id: string): number {
    const year = currentYear();
    return view.gifts.filter((g) => g.recipients.some((r) => r.person_id === id) && (!g.event_id || view.events.find((e) => e.id === g.event_id)?.year === year)).length;
  }
</script>

<PageHeader title={t('nav.people')}>
  {#snippet actions()}
    <button type="button" class="btn" onclick={() => (managing = true)} data-testid="groups-manage"><Settings2 size={17} aria-hidden="true" />{t('groups.manage')}</button>
    <button type="button" class="btn btn-primary" onclick={() => (creating = true)} data-testid="person-new"><Plus size={18} aria-hidden="true" />{t('people.new')}</button>
  {/snippet}
</PageHeader>

<SplitView hasDetail={!!personId}>
  {#snippet list()}
    <div class="relative mb-4 max-w-md">
      <Search size={17} class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-muted" aria-hidden="true" />
      <input type="search" class="input pl-9" placeholder={t('people.search')} aria-label={t('common.search')} bind:value={query} data-testid="people-search" />
    </div>
    {#if view.activePeople.length === 0}
      <EmptyState title={t('people.empty')} text={t('people.emptyHint')}>
        <button type="button" class="btn btn-primary" onclick={() => (creating = true)}>{t('people.new')}</button>
      </EmptyState>
    {:else if sections.length === 0}
      <p class="text-muted">{t('common.nothingFound')}</p>
    {:else}
      <div class="space-y-6" data-testid="people-list">
        {#each sections as section (section.id)}
          <section aria-labelledby="pg-{section.id}">
            <h2 id="pg-{section.id}" class="mb-2 text-lg font-semibold">{section.label} <span class="text-sm font-normal text-muted">({section.people.length})</span></h2>
            <ul class="m-0 grid list-none gap-2 p-0 {personId ? '' : 'md:grid-cols-2 xl:grid-cols-3'}">
              {#each section.people as p (p.id)}
                {@const next = nextOccurrence(p.birth_date)}
                <li>
                  <a
                    href="/people/{p.id}"
                    class="card flex min-h-16 items-center gap-3 p-3 text-ink no-underline hover:bg-surface-2 {p.id === personId ? 'ring-2 ring-primary' : ''}"
                    data-testid="person-card"
                    data-person-id={p.id}
                  >
                    <Avatar person={p} size={44} />
                    <span class="min-w-0 flex-1">
                      <span class="block truncate font-semibold">{p.name}{#if p.id === view.myPersonId} <span class="badge ml-1">{t('overview.you')}</span>{/if}</span>
                      <span class="block truncate text-sm text-muted">
                        {#if next}{t('people.birthday')}: {formatDate(next, intlLocale())} ({countdownLabel(daysUntil(next))}){:else}{t('people.giftsThisYear', { n: giftCount(p.id) })}{/if}
                      </span>
                    </span>
                  </a>
                </li>
              {/each}
            </ul>
          </section>
        {/each}
      </div>
    {/if}
  {/snippet}
  {#snippet detail()}
    {#if personId}<PersonDetail {personId} onclose={() => navigate('/people')} />{/if}
  {/snippet}
</SplitView>

<Modal bind:open={creating} title={t('people.new')} testid="person-create-dialog" wide>
  {#if creating}<PersonForm onclose={() => (creating = false)} />{/if}
</Modal>
<Modal bind:open={managing} title={t('groups.manage')} testid="groups-dialog">
  {#if managing}<GroupsManager />{/if}
</Modal>
