<script lang="ts">
  import { currencyCode } from '../lib/currency.svelte';
  import { getLocale, intlLocale, t } from '../lib/i18n/index.svelte';
  import { currencySymbol, moneyToInput, tryParseMoney } from '../lib/money';

  interface Props {
    id: string;
    value: number | null | undefined;
    invalid?: boolean;
    placeholder?: string;
    testid?: string;
    disabled?: boolean;
    'aria-label'?: string;
    onchange?: (v: number | null) => void;
    /** Fired on blur / Enter when the (valid) value differs from the value at focus. */
    oncommit?: (v: number | null) => void;
  }
  let {
    id,
    value = $bindable(),
    invalid = $bindable(),
    placeholder = '0',
    testid,
    disabled = false,
    'aria-label': ariaLabel,
    onchange,
    oncommit
  }: Props = $props();

  // The parser accepts both separators; the formatted value follows the UI language.
  const decimalSeparator = $derived(getLocale() === 'en' ? '.' : ',');
  const symbol = $derived(currencySymbol(intlLocale(), currencyCode()));

  let text = $state(moneyToInput(value, getLocale() === 'en' ? '.' : ','));
  let last: number | null | undefined = value;

  $effect(() => {
    if (value !== last) {
      last = value;
      text = moneyToInput(value, decimalSeparator);
      invalid = false;
    }
  });

  function handleInput() {
    const r = tryParseMoney(text);
    if (r.ok) {
      last = r.value;
      value = r.value;
      invalid = false;
      onchange?.(r.value);
    } else {
      invalid = true;
    }
  }

  let focusValue: number | null | undefined;

  function handleFocus() {
    focusValue = value;
  }

  function handleBlur() {
    if (invalid) return;
    text = moneyToInput(value, decimalSeparator);
    if (value !== focusValue) {
      focusValue = value;
      oncommit?.(value ?? null);
    }
  }

  function handleKey(e: KeyboardEvent) {
    if (e.key === 'Enter' && oncommit) {
      e.preventDefault();
      (e.currentTarget as HTMLInputElement).blur();
    }
  }
</script>

<div class="relative">
  <input
    {id}
    class="input pr-12 text-right tabular-nums"
    type="text"
    inputmode="decimal"
    autocomplete="off"
    {placeholder}
    {disabled}
    aria-label={ariaLabel}
    aria-invalid={invalid ?? false}
    aria-describedby={invalid ? `${id}-error` : undefined}
    data-testid={testid}
    bind:value={text}
    oninput={handleInput}
    onblur={handleBlur}
    onfocus={handleFocus}
    onkeydown={handleKey}
  />
  <span class="pointer-events-none absolute inset-y-0 right-3 flex items-center text-sm text-muted" aria-hidden="true">{symbol}</span>
  {#if invalid}<span class="sr-only" id="{id}-error">{t('error.field.invalid')}</span>{/if}
</div>
