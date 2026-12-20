// Date helpers. The app works in Europe/Prague; dates are "YYYY-MM-DD" (or "--MM-DD" for recurring day-of-year).

export const TIMEZONE = 'Europe/Prague';

const ymdFormatter = new Intl.DateTimeFormat('en-CA', {
  timeZone: TIMEZONE,
  year: 'numeric',
  month: '2-digit',
  day: '2-digit'
});

/** Today in Europe/Prague as `YYYY-MM-DD`. */
export function today(now: Date = new Date()): string {
  const parts = ymdFormatter.formatToParts(now);
  const get = (t: string) => parts.find((p) => p.type === t)?.value ?? '';
  return `${get('year')}-${get('month')}-${get('day')}`;
}

export function currentYear(now: Date = new Date()): number {
  return Number(today(now).slice(0, 4));
}

const YMD = /^(\d{4})-(\d{2})-(\d{2})$/;
const MD = /^--(\d{2})-(\d{2})$/;

export function isValidDate(s: string): boolean {
  const m = YMD.exec(s);
  if (!m) return false;
  const y = Number(m[1]);
  const mo = Number(m[2]);
  const d = Number(m[3]);
  const dt = new Date(Date.UTC(y, mo - 1, d));
  return dt.getUTCFullYear() === y && dt.getUTCMonth() === mo - 1 && dt.getUTCDate() === d;
}

export function isValidRecurringDate(s: string): boolean {
  const m = MD.exec(s);
  if (!m) return false;
  const mo = Number(m[1]);
  const d = Number(m[2]);
  // Leap year used so that --02-29 is accepted.
  const dt = new Date(Date.UTC(2024, mo - 1, d));
  return dt.getUTCMonth() === mo - 1 && dt.getUTCDate() === d;
}

function utcDay(s: string): number {
  const m = YMD.exec(s);
  if (!m) return NaN;
  return Date.UTC(Number(m[1]), Number(m[2]) - 1, Number(m[3])) / 86_400_000;
}

/** Whole days from `from` to `to` (negative when `to` is earlier). */
export function daysBetween(from: string, to: string): number {
  return Math.round(utcDay(to) - utcDay(from));
}

export function daysUntil(date: string, now: string = today()): number {
  return daysBetween(now, date);
}

export function addDays(date: string, days: number): string {
  const t = new Date(utcDay(date) * 86_400_000 + days * 86_400_000);
  return `${String(t.getUTCFullYear()).padStart(4, '0')}-${String(t.getUTCMonth() + 1).padStart(2, '0')}-${String(t.getUTCDate()).padStart(2, '0')}`;
}

/** Month/day of `YYYY-MM-DD` or `--MM-DD`; null for anything else. */
export function monthDay(s: string | null | undefined): { month: number; day: number; year: number | null } | null {
  if (!s) return null;
  const a = YMD.exec(s);
  if (a) return { year: Number(a[1]), month: Number(a[2]), day: Number(a[3]) };
  const b = MD.exec(s);
  if (b) return { year: null, month: Number(b[1]), day: Number(b[2]) };
  return null;
}

/** Next occurrence (>= today) of a recurring birthday / name day as `YYYY-MM-DD`. */
export function nextOccurrence(s: string | null | undefined, now: string = today()): string | null {
  const md = monthDay(s);
  if (!md) return null;
  const y = Number(now.slice(0, 4));
  for (const year of [y, y + 1, y + 2, y + 3, y + 4]) {
    // Feb 29 falls back to the next leap year.
    const candidate = `${String(year).padStart(4, '0')}-${String(md.month).padStart(2, '0')}-${String(md.day).padStart(2, '0')}`;
    if (isValidDate(candidate) && candidate >= now) return candidate;
  }
  return null;
}

/** Age the person turns at the next birthday (null when the year is unknown). */
export function turningAge(birth: string | null | undefined, now: string = today()): number | null {
  const md = monthDay(birth);
  if (!md || md.year === null) return null;
  const next = nextOccurrence(birth, now);
  if (!next) return null;
  return Number(next.slice(0, 4)) - md.year;
}

const cache = new Map<string, Intl.DateTimeFormat>();
function cached(locale: string, key: string, opts: Intl.DateTimeFormatOptions): Intl.DateTimeFormat {
  const k = `${locale}|${key}`;
  let f = cache.get(k);
  if (!f) {
    f = new Intl.DateTimeFormat(locale, { timeZone: 'UTC', ...opts });
    cache.set(k, f);
  }
  return f;
}

/** `20. 12. 2026` (cs) / `20 Dec 2026` (en). Accepts `--MM-DD` (day and month only). */
export function formatDate(s: string | null | undefined, locale = 'cs'): string {
  if (!s) return '–';
  const md = monthDay(s);
  if (!md) return s;
  if (md.year === null) {
    return cached(locale, 'dm', { day: 'numeric', month: 'numeric' }).format(new Date(Date.UTC(2024, md.month - 1, md.day)));
  }
  return cached(locale, 'dmy', { day: 'numeric', month: 'numeric', year: 'numeric' }).format(
    new Date(Date.UTC(md.year, md.month - 1, md.day))
  );
}

/** `neděle 20. prosince 2026` */
export function formatDateLong(s: string | null | undefined, locale = 'cs'): string {
  const md = monthDay(s);
  if (!md || md.year === null) return formatDate(s, locale);
  return cached(locale, 'long', { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' }).format(
    new Date(Date.UTC(md.year, md.month - 1, md.day))
  );
}

export function formatMonth(ym: string, locale = 'cs'): string {
  const m = /^(\d{4})-(\d{2})$/.exec(ym);
  if (!m) return ym;
  return cached(locale, 'month', { month: 'long', year: 'numeric' }).format(new Date(Date.UTC(Number(m[1]), Number(m[2]) - 1, 1)));
}

export function formatMonthShort(ym: string, locale = 'cs'): string {
  const m = /^(\d{4})-(\d{2})$/.exec(ym);
  if (!m) return ym;
  return cached(locale, 'monthShort', { month: 'short' }).format(new Date(Date.UTC(Number(m[1]), Number(m[2]) - 1, 1)));
}

/** Timestamp (RFC 3339) in Europe/Prague local time. */
export function formatDateTime(ts: string | number | null | undefined, locale = 'cs'): string {
  if (ts === null || ts === undefined) return '–';
  const d = typeof ts === 'number' ? new Date(ts) : new Date(ts);
  if (Number.isNaN(d.getTime())) return String(ts);
  return new Intl.DateTimeFormat(locale, {
    timeZone: TIMEZONE,
    day: 'numeric',
    month: 'numeric',
    year: 'numeric',
    hour: '2-digit',
    minute: '2-digit'
  }).format(d);
}

export function formatTime(ts: number, locale = 'cs'): string {
  return new Intl.DateTimeFormat(locale, { timeZone: TIMEZONE, hour: '2-digit', minute: '2-digit' }).format(new Date(ts));
}

/** `YYYY-MM-DD` part of an RFC 3339 timestamp in Europe/Prague (for date inputs). */
export function dateOfTimestamp(ts: string): string {
  return today(new Date(ts));
}

export function shiftYear(date: string, year: number): string {
  const md = monthDay(date);
  if (!md) return date;
  let d = `${String(year).padStart(4, '0')}-${String(md.month).padStart(2, '0')}-${String(md.day).padStart(2, '0')}`;
  if (!isValidDate(d)) d = `${String(year).padStart(4, '0')}-${String(md.month).padStart(2, '0')}-28`;
  return d;
}

/** Parse `24. 12.`, `24.12`, `24/12`, `12-24` → `--12-24`; null when invalid. */
export function parseMonthDay(input: string): string | null {
  const m = /^\s*(\d{1,2})\s*[./-]\s*(\d{1,2})\s*\.?\s*$/.exec(input);
  if (!m) return null;
  const day = Number(m[1]);
  const month = Number(m[2]);
  const s = `--${String(month).padStart(2, '0')}-${String(day).padStart(2, '0')}`;
  return isValidRecurringDate(s) ? s : null;
}

/** `--12-24` → `24. 12.` for editing. */
export function monthDayToInput(s: string | null | undefined): string {
  const md = monthDay(s);
  return md ? `${md.day}. ${md.month}.` : '';
}
