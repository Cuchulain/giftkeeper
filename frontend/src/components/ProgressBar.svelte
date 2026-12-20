<script lang="ts">
  let { value, max, over = false, label }: { value: number; max: number; over?: boolean; label: string } = $props();
  const pct = $derived(max <= 0 ? 0 : Math.min(100, Math.round((value / max) * 100)));
</script>

<div class="progress" class:over role="progressbar" aria-label={label} aria-valuemin={0} aria-valuemax={max} aria-valuenow={Math.min(value, max)}>
  <span style="width:{pct}%"></span>
</div>
