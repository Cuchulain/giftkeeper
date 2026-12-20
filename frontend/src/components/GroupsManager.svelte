<script lang="ts">
  import { Plus, Trash2 } from '@lucide/svelte';
  import { create, mutate, remove } from '../lib/data.svelte';
  import { t } from '../lib/i18n/index.svelte';
  import { groupLabel, view } from '../lib/view.svelte';
  import Modal from './Modal.svelte';
  import type { Group } from '../lib/types';

  let newName = $state('');
  let toDelete = $state<Group | null>(null);
  let confirmOpen = $state(false);

  async function add(e: SubmitEvent) {
    e.preventDefault();
    const n = newName.trim();
    if (!n) return;
    const order = Math.max(0, ...view.groups.map((g) => g.sort_order)) + 1;
    await create('group', { name: n, sort_order: order, builtin: null });
    newName = '';
  }

  async function removeGroup() {
    const g = toDelete;
    if (!g) return;
    confirmOpen = false;
    for (const p of view.people.filter((p) => p.group_id === g.id)) await mutate('person', p.id, { group_id: null });
    await remove('group', g.id);
    toDelete = null;
  }
</script>

<div class="space-y-3" data-testid="groups-manager">
  <ul class="m-0 list-none space-y-2 p-0">
    {#each view.groups as g (g.id)}
      <li class="flex items-center gap-2">
        {#if g.builtin}
          <span class="input flex items-center bg-surface-2">{groupLabel(g)}</span>
          <span class="badge shrink-0">{t('groups.builtin')}</span>
        {:else}
          <input
            class="input"
            value={g.name}
            maxlength="200"
            aria-label={t('groups.rename', { name: g.name })}
            onchange={(e) => { const v = e.currentTarget.value.trim(); if (v && v !== g.name) void mutate('group', g.id, { name: v }); else e.currentTarget.value = g.name; }}
          />
          <button type="button" class="btn btn-icon btn-ghost" aria-label={t('groups.delete', { name: g.name })} onclick={() => { toDelete = g; confirmOpen = true; }}><Trash2 size={17} aria-hidden="true" /></button>
        {/if}
      </li>
    {/each}
  </ul>
  <form class="flex gap-2" onsubmit={add}>
    <label class="sr-only" for="grp-new">{t('groups.newName')}</label>
    <input id="grp-new" class="input" placeholder={t('groups.newName')} maxlength="200" bind:value={newName} data-testid="group-new-name" />
    <button type="submit" class="btn btn-primary" data-testid="group-add"><Plus size={17} aria-hidden="true" />{t('common.add')}</button>
  </form>
</div>

<Modal bind:open={confirmOpen} title={t('groups.deleteTitle')}>
  <p>{t('groups.deleteConfirm', { name: toDelete?.name ?? '' })}</p>
  {#snippet footer()}
    <button type="button" class="btn" onclick={() => (confirmOpen = false)}>{t('common.cancel')}</button>
    <button type="button" class="btn btn-danger" onclick={removeGroup}>{t('common.delete')}</button>
  {/snippet}
</Modal>
