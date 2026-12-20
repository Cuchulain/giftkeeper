<script lang="ts">
  import type { Snippet } from 'svelte';
  let { title, subtitle, actions }: { title: string; subtitle?: string; actions?: Snippet } = $props();
</script>

<div class="mb-4 flex flex-wrap items-end justify-between gap-3">
  <div class="min-w-0">
    <h1 class="text-2xl font-semibold sm:text-3xl">{title}</h1>
    {#if subtitle}<p class="mt-0.5 text-muted">{subtitle}</p>{/if}
  </div>
  {#if actions}<div class="flex flex-wrap items-center gap-2 no-print">{@render actions()}</div>{/if}
</div>
