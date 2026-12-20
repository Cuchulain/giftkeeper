<script lang="ts">
  import type { Snippet } from 'svelte';
  import { t } from '../lib/i18n/index.svelte';

  interface Props {
    hasDetail: boolean;
    list: Snippet;
    detail: Snippet;
  }
  let { hasDetail, list, detail }: Props = $props();
</script>

<!-- Desktop: list and detail side by side. Mobile: only the detail when one is open (full page). -->
<div class="lg:grid lg:items-start lg:gap-5" class:lg:grid-cols-[minmax(0,1fr)_30rem]={hasDetail}>
  <div class:hidden={hasDetail} class:lg:block={hasDetail} class="min-w-0">{@render list()}</div>
  {#if hasDetail}
    <aside class="anim-in min-w-0 lg:sticky lg:top-20 lg:max-h-[calc(100dvh-6rem)] lg:overflow-y-auto" aria-label={t('common.detail')}>
      {@render detail()}
    </aside>
  {/if}
</div>
