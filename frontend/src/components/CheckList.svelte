<script module lang="ts">
  export interface CheckItem {
    id: string;
    label: string;
    hint?: string;
  }
</script>

<script lang="ts">
  import { t } from '../lib/i18n/index.svelte';

  interface Props {
    legend: string;
    items: CheckItem[];
    selected: string[];
    testid?: string;
    onchange?: (selected: string[]) => void;
  }
  let { legend, items, selected = $bindable(), testid, onchange }: Props = $props();
  let query = $state('');
  const shown = $derived(
    query.trim() === '' ? items : items.filter((i) => i.label.toLowerCase().includes(query.trim().toLowerCase()) || selected.includes(i.id))
  );

  function toggle(id: string, checked: boolean) {
    const next = checked ? [...selected, id] : selected.filter((x) => x !== id);
    selected = next;
    onchange?.(next);
  }
</script>

<fieldset class="min-w-0" data-testid={testid}>
  <legend class="label">{legend}</legend>
  {#if items.length > 8}
    <input class="input mb-2" type="search" placeholder={t('common.search')} aria-label={t('common.search')} bind:value={query} />
  {/if}
  <div class="max-h-56 overflow-y-auto rounded-xl border border-line bg-surface p-1">
    {#each shown as item (item.id)}
      <label class="flex min-h-10 cursor-pointer items-center gap-3 rounded-lg px-2 py-1 hover:bg-surface-2 pointer-coarse:min-h-11">
        <input
          type="checkbox"
          class="size-5 accent-[var(--primary)]"
          checked={selected.includes(item.id)}
          onchange={(e) => toggle(item.id, e.currentTarget.checked)}
          data-testid={testid ? `${testid}-${item.id}` : undefined}
        />
        <span class="min-w-0 flex-1 truncate">{item.label}</span>
        {#if item.hint}<span class="hint">{item.hint}</span>{/if}
      </label>
    {:else}
      <p class="px-2 py-2 text-sm text-muted">{t('common.nothingFound')}</p>
    {/each}
  </div>
</fieldset>
