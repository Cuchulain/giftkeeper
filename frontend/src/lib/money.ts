// Money helpers. Amounts are integers in haléře. No floating-point arithmetic is used on amounts:
// parsing is done on strings, formatting splits integer part and fraction by integer division.

export const MAX_MONEY = 100_000_000_000;

export type ParsedMoney = { ok: true; value: number | null } | { ok: false; error: 'invalid' | 'out_of_range' };

/**
 * Parse user input like `1 299,50`, `1299.5`, `1.299,50`, `1,299.50`, `129 Kč`, `129,-` into haléře.
 * Pure string operations. Empty input → `{ ok: true, value: null }`.
 * Separator rules: when both `,` and `.` occur the last one is the decimal separator; a separator that
 * repeats is a thousands separator; a single separator is decimal unless exactly three digits follow it
 * and 1–3 digits precede it (`1.299` = 1 299 Kč).
 */
export function tryParseMoney(input: string): ParsedMoney {
  const s = input
    .replace(/[\s\u00a0\u202f\u2009]/g, '')
    .replace(/(kč|czk)$/i, '')
    .replace(/[,.]-$/, '');
  if (s === '') return { ok: true, value: null };
  if (!/^[0-9.,]+$/.test(s)) return { ok: false, error: 'invalid' };

  const lastComma = s.lastIndexOf(',');
  const lastDot = s.lastIndexOf('.');
  const lastSep = Math.max(lastComma, lastDot);
  let intPart = s;
  let frac = '';

  if (lastSep !== -1) {
    const hasBoth = lastComma !== -1 && lastDot !== -1;
    const sepChar = s.charAt(lastSep);
    const sepCount = s.split(sepChar).length - 1;
    const thousandsOk = (str: string, sep: RegExp) => {
      const groups = str.split(sep);
      return groups.every((g, i) => (i === 0 ? g.length >= 1 && g.length <= 3 : g.length === 3));
    };
    if (hasBoth) {
      const other = sepChar === ',' ? '.' : ',';
      const head = s.slice(0, lastSep);
      if (head.includes(sepChar) || !thousandsOk(head, other === '.' ? /\./ : /,/)) return { ok: false, error: 'invalid' };
      intPart = head.split(other).join('');
      frac = s.slice(lastSep + 1);
    } else if (sepCount > 1) {
      if (!thousandsOk(s, sepChar === '.' ? /\./ : /,/)) return { ok: false, error: 'invalid' };
      intPart = s.split(sepChar).join('');
    } else {
      const head = s.slice(0, lastSep);
      const tail = s.slice(lastSep + 1);
      if (tail.length === 3 && /^[1-9][0-9]{0,2}$/.test(head)) {
        intPart = head + tail;
      } else if (tail.length <= 2) {
        intPart = head;
        frac = tail;
      } else {
        return { ok: false, error: 'invalid' };
      }
    }
  }
  if (frac.length > 2) return { ok: false, error: 'invalid' };
  if (intPart === '') intPart = '0';
  if (!/^[0-9]+$/.test(intPart) || (frac !== '' && !/^[0-9]+$/.test(frac))) return { ok: false, error: 'invalid' };
  if (intPart.replace(/^0+(?=\d)/, '').length > 12) return { ok: false, error: 'out_of_range' };
  const value = Number(intPart) * 100 + Number((frac + '00').slice(0, 2));
  if (!Number.isSafeInteger(value) || value > MAX_MONEY) return { ok: false, error: 'out_of_range' };
  return { ok: true, value };
}

/** Parse to haléře; `null` for empty or invalid input. */
export function parseMoney(input: string): number | null {
  const r = tryParseMoney(input);
  return r.ok ? r.value : null;
}

/** Plain editable representation (`1299,5` → "1299,50"; whole amounts without decimals), used in inputs. */
export function moneyToInput(amount: number | null | undefined, decimalSeparator = ','): string {
  if (amount === null || amount === undefined) return '';
  const neg = amount < 0;
  const abs = Math.abs(amount);
  const whole = Math.trunc(abs / 100);
  const cents = abs % 100;
  const base = String(whole);
  const out = cents === 0 ? base : `${base}${decimalSeparator}${String(cents).padStart(2, '0')}`;
  return neg ? `-${out}` : out;
}

/** Currency symbol as `formatMoney` shows it for the locale (`Kč` in Czech, `CZK` in English). */
export function currencySymbol(locale = 'cs-CZ', currency = 'CZK'): string {
  return nf(locale, currency, false).formatToParts(0).find((p) => p.type === 'currency')?.value ?? currency;
}

const fmtCache = new Map<string, Intl.NumberFormat>();
function nf(locale: string, currency: string, fraction: boolean): Intl.NumberFormat {
  const key = `${locale}|${currency}|${fraction}`;
  let f = fmtCache.get(key);
  if (!f) {
    f = new Intl.NumberFormat(locale, {
      style: 'currency',
      currency,
      minimumFractionDigits: fraction ? 2 : 0,
      maximumFractionDigits: fraction ? 2 : 0
    });
    fmtCache.set(key, f);
  }
  return f;
}

/**
 * Format haléře as currency. Whole-crown amounts are shown without decimals; others with two.
 * The integer/fraction split is done with integer arithmetic; Intl only receives a decimal string
 * representation through `format` of a bigint-free exact value (whole crowns) or a two-decimal number
 * that is exactly representable to cent precision for any safe amount (< 2^53/100).
 */
export function formatMoney(amount: number | null | undefined, locale = 'cs-CZ', currency = 'CZK'): string {
  if (amount === null || amount === undefined) return '–';
  const neg = amount < 0;
  const abs = Math.abs(amount);
  const whole = Math.trunc(abs / 100);
  const cents = abs % 100;
  const sign = neg ? -1 : 1;
  if (cents === 0) return nf(locale, currency, false).format(sign * whole);
  // Number(`${whole}.${cents}`) is the nearest double to the exact decimal; Intl rounds to 2 places
  // using the decimal value, so the display is exact.
  const dec = `${whole}.${String(cents).padStart(2, '0')}`;
  return nf(locale, currency, true).format(sign * Number(dec));
}

/** Compact formatting for chart axes (e.g. `12 tis.`). Display only. */
export function formatMoneyCompact(amount: number, locale = 'cs-CZ'): string {
  const crowns = Math.trunc(amount / 100);
  return new Intl.NumberFormat(locale, { notation: 'compact', maximumFractionDigits: 1 }).format(crowns);
}

/** CSV style `1234,50` (Czech Excel): always two decimals. */
export function formatMoneyCsv(amount: number): string {
  const whole = Math.trunc(amount / 100);
  return `${whole},${String(amount % 100).padStart(2, '0')}`;
}

export function isValidMoney(value: unknown): value is number {
  return typeof value === 'number' && Number.isSafeInteger(value) && value >= 0 && value <= MAX_MONEY;
}

/** Add amounts (all integers). */
export function sum(values: Iterable<number>): number {
  let t = 0;
  for (const v of values) t += v;
  return t;
}
