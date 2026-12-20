<script lang="ts">
  import type { Snippet } from 'svelte';
  import { t } from '../lib/i18n/index.svelte';

  interface Props {
    label: string;
    id: string;
    /** Validation code from the API (`required`, `too_long`, …) or an already translated message. */
    error?: string | null;
    hint?: string;
    required?: boolean;
    class?: string;
    children: Snippet;
  }
  let { label, id, error = null, hint, required = false, class: cls = '', children }: Props = $props();

  const message = $derived.by(() => {
    if (!error) return '';
    const known = ['required', 'too_long', 'invalid', 'out_of_range', 'unknown_reference', 'forbidden_field'] as const;
    return (known as readonly string[]).includes(error) ? t(`error.field.${error as (typeof known)[number]}`) : error;
  });
</script>

<div class={cls}>
  <label class="label" for={id}>{label}{#if required}<span aria-hidden="true" class="text-danger"> *</span>{/if}</label>
  {@render children()}
  {#if hint && !error}<p class="hint mt-1" id="{id}-hint">{hint}</p>{/if}
  {#if error}<p class="field-error" id="{id}-error" role="alert">{message}</p>{/if}
</div>
