<script lang="ts">
  import type { Snippet } from 'svelte';
  let { title, text, children }: { title: string; text?: string; children?: Snippet } = $props();
</script>

<div class="card card-pad flex flex-col items-center gap-2 py-10 text-center">
  <p class="font-serif text-lg font-semibold">{title}</p>
  {#if text}<p class="max-w-md text-muted">{text}</p>{/if}
  {#if children}<div class="mt-2 flex flex-wrap justify-center gap-2">{@render children()}</div>{/if}
</div>
