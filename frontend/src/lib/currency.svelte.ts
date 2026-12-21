// Instance currency (server setting `currency`). Reactive: everything formatted through `money()` re-renders
// when it changes. Cached in the signed-in user's local database so an offline start shows the right currency.
import { get } from './api';
import { getMetaValue, setMetaValue } from './data.svelte';
import { intlLocale } from './i18n/index.svelte';
import { formatMoney } from './money';
import type { Settings } from './types';

const DEFAULT_CURRENCY = 'CZK';
const state = $state({ code: DEFAULT_CURRENCY });

export function currencyCode(): string {
  return state.code;
}

/** Apply a currency the server confirmed and remember it for offline starts (requires open user data). */
export async function setCurrency(code: string): Promise<void> {
  state.code = code;
  await setMetaValue('currency', code);
}

/** After the user's data is open: the cached currency right away, then the server's when online. */
export async function loadCurrency(): Promise<void> {
  const cached = await getMetaValue<string>('currency');
  if (cached) state.code = cached;
  try {
    const settings = await get<Settings>('/settings');
    await setCurrency(settings.currency);
  } catch {
    /* offline or session not ready: keep the cached value */
  }
}

/** On sign-out the next user starts from the default until their data loads. */
export function resetCurrency(): void {
  state.code = DEFAULT_CURRENCY;
}

/** Amount in minor units formatted in the UI language and the instance currency. */
export function money(amount: number | null | undefined): string {
  return formatMoney(amount, intlLocale(), state.code);
}
