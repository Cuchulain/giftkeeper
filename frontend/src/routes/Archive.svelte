<script lang="ts">
  import { ArchiveRestore } from '@lucide/svelte';
  import { mutate } from '../lib/data.svelte';
  import { formatDate } from '../lib/dates';
  import { intlLocale, t } from '../lib/i18n/index.svelte';
  import { toast } from '../lib/toast.svelte';
  import { view } from '../lib/view.svelte';
  import PageHeader from '../components/PageHeader.svelte';

  const people = $derived(view.people.filter((p) => p.archived));
  const seasons = $derived(view.seasons.filter((s) => s.archived));
  const archivedEvents = $derived(view.events.filter((e) => e.status === 'archived'));
  const completedEvents = $derived(view.events.filter((e) => e.status === 'completed'));

  const done = () => toast(t('archive.restored'), 'success');
</script>

<PageHeader title={t('nav.archive')} subtitle={t('archive.subtitle')} />

<div class="grid gap-5 lg:grid-cols-2">
  <section class="card card-pad" aria-labelledby="ar-people" data-testid="archive-people">
    <h2 id="ar-people" class="mb-2 text-lg font-semibold">{t('archive.people')} ({people.length})</h2>
    {#if people.length === 0}<p class="text-sm text-muted">{t('archive.none')}</p>{:else}
      <ul class="m-0 list-none divide-y divide-line p-0">
        {#each people as p (p.id)}
          <li class="flex items-center justify-between gap-2 py-2">
            <a href="/people/{p.id}" class="font-medium">{p.name}</a>
            <button type="button" class="btn btn-sm" data-testid="restore-person-{p.id}" onclick={() => mutate('person', p.id, { archived: false }).then(done)}><ArchiveRestore size={15} aria-hidden="true" />{t('common.restore')}</button>
          </li>
        {/each}
      </ul>
    {/if}
  </section>

  <section class="card card-pad" aria-labelledby="ar-seasons" data-testid="archive-seasons">
    <h2 id="ar-seasons" class="mb-2 text-lg font-semibold">{t('archive.seasons')} ({seasons.length})</h2>
    {#if seasons.length === 0}<p class="text-sm text-muted">{t('archive.none')}</p>{:else}
      <ul class="m-0 list-none divide-y divide-line p-0">
        {#each seasons as s (s.id)}
          <li class="flex items-center justify-between gap-2 py-2">
            <a href="/seasons/{s.id}" class="font-medium">{s.name}</a>
            <button type="button" class="btn btn-sm" data-testid="restore-season-{s.id}" onclick={() => mutate('season', s.id, { archived: false }).then(done)}><ArchiveRestore size={15} aria-hidden="true" />{t('common.restore')}</button>
          </li>
        {/each}
      </ul>
    {/if}
  </section>

  <section class="card card-pad" aria-labelledby="ar-completed" data-testid="archive-completed">
    <h2 id="ar-completed" class="mb-2 text-lg font-semibold">{t('archive.completedEvents')} ({completedEvents.length})</h2>
    {#if completedEvents.length === 0}<p class="text-sm text-muted">{t('archive.none')}</p>{:else}
      <ul class="m-0 list-none divide-y divide-line p-0">
        {#each completedEvents as e (e.id)}
          <li class="flex flex-wrap items-center justify-between gap-2 py-2">
            <span><a href="/events/{e.id}" class="font-medium">{e.name}</a> <span class="text-sm text-muted">{formatDate(e.date, intlLocale())}</span></span>
            <span class="flex gap-2">
              <button type="button" class="btn btn-sm" onclick={() => mutate('event', e.id, { status: 'active' }).then(done)}>{t('archive.reopen')}</button>
              <button type="button" class="btn btn-sm" onclick={() => mutate('event', e.id, { status: 'archived' })}>{t('common.archive')}</button>
            </span>
          </li>
        {/each}
      </ul>
    {/if}
  </section>

  <section class="card card-pad" aria-labelledby="ar-events" data-testid="archive-events">
    <h2 id="ar-events" class="mb-2 text-lg font-semibold">{t('archive.events')} ({archivedEvents.length})</h2>
    {#if archivedEvents.length === 0}<p class="text-sm text-muted">{t('archive.none')}</p>{:else}
      <ul class="m-0 list-none divide-y divide-line p-0">
        {#each archivedEvents as e (e.id)}
          <li class="flex items-center justify-between gap-2 py-2">
            <span><a href="/events/{e.id}" class="font-medium">{e.name}</a> <span class="text-sm text-muted">{formatDate(e.date, intlLocale())}</span></span>
            <button type="button" class="btn btn-sm" data-testid="restore-event-{e.id}" onclick={() => mutate('event', e.id, { status: 'active' }).then(done)}><ArchiveRestore size={15} aria-hidden="true" />{t('common.restore')}</button>
          </li>
        {/each}
      </ul>
    {/if}
  </section>
</div>
