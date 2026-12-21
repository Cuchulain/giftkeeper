import { describe, expect, it } from 'vitest';
import { currencySymbol, formatMoney, formatMoneyCsv, moneyToInput, parseMoney, tryParseMoney, MAX_MONEY } from './money';

describe('parseMoney', () => {
  it.each([
    ['129', 12900],
    ['1 299,50', 129950],
    ['1\u00a0299,50', 129950],
    ['1299.5', 129950],
    ['1299,5', 129950],
    ['0,5', 50],
    [',5', 50],
    ['.07', 7],
    ['1.299,50', 129950],
    ['1,299.50', 129950],
    ['1 234 567,89', 123456789],
    ['1,234,567', 123456700],
    ['1.299', 129900],
    ['12,345', 1234500],
    ['129 Kč', 12900],
    ['129,-', 12900],
    ['129 CZK', 12900],
    ['0', 0],
    ['007', 700],
    ['12,', 1200],
    ['19.99', 1999]
  ])('parses %j as %i haléře', (input, expected) => {
    expect(parseMoney(input)).toBe(expected);
  });

  it('treats empty input as "not set"', () => {
    expect(tryParseMoney('')).toEqual({ ok: true, value: null });
    expect(tryParseMoney('   ')).toEqual({ ok: true, value: null });
  });

  it.each(['abc', '12a', '1,2,3,4x', '1.2345', '12,345,6', '1,50.3', '-5', '1e3', '0.125', '1,23,456'])(
    'rejects %j',
    (input) => {
      expect(tryParseMoney(input)).toEqual({ ok: false, error: 'invalid' });
    }
  );

  it('rejects amounts above the maximum', () => {
    expect(parseMoney(String(MAX_MONEY / 100))).toBe(MAX_MONEY);
    expect(tryParseMoney('1000000000,01')).toEqual({ ok: false, error: 'out_of_range' });
    expect(tryParseMoney('99999999999999999999')).toEqual({ ok: false, error: 'out_of_range' });
  });

  it('never goes through float arithmetic (0,29 and 1,15 stay exact)', () => {
    expect(parseMoney('0,29')).toBe(29);
    expect(parseMoney('1,15')).toBe(115);
    expect(parseMoney('4.35')).toBe(435);
    expect(parseMoney('1.005')).toBe(100500);
  });
});

describe('formatMoney', () => {
  const norm = (s: string) => s.replace(/\s/g, ' ');
  it('formats whole crowns without decimals', () => {
    expect(norm(formatMoney(12900))).toBe('129 Kč');
    expect(norm(formatMoney(0))).toBe('0 Kč');
  });
  it('formats fractions with two decimals and Czech grouping', () => {
    expect(norm(formatMoney(129950))).toBe('1 299,50 Kč');
    expect(norm(formatMoney(5))).toBe('0,05 Kč');
    expect(norm(formatMoney(123456789))).toBe('1 234 567,89 Kč');
  });
  it('handles null and negative values', () => {
    expect(formatMoney(null)).toBe('–');
    expect(norm(formatMoney(-5050))).toContain('50,50');
  });
});

describe('currencySymbol', () => {
  it('matches the symbol formatMoney uses for the locale', () => {
    expect(currencySymbol('cs-CZ')).toBe('Kč');
    expect(currencySymbol('en-GB')).toBe('CZK');
    expect(formatMoney(129900, 'en-GB')).toContain(currencySymbol('en-GB'));
    expect(formatMoney(129900, 'cs-CZ')).toContain(currencySymbol('cs-CZ'));
  });

  it('follows the instance currency in both UI languages', () => {
    expect(currencySymbol('cs-CZ', 'EUR')).toBe('€');
    expect(currencySymbol('en-GB', 'EUR')).toBe('€');
    expect(formatMoney(129950, 'en-GB', 'EUR')).toBe('€1,299.50');
    expect(formatMoney(129900, 'cs-CZ', 'EUR').replace(/\s/g, ' ')).toBe('1 299 €');
  });
});

describe('moneyToInput / csv', () => {
  it('round-trips with parseMoney', () => {
    for (const v of [0, 5, 50, 12900, 129950, 123456789]) {
      expect(parseMoney(moneyToInput(v))).toBe(v);
    }
  });
  it('writes whole amounts without decimals and csv with two', () => {
    expect(moneyToInput(12900)).toBe('129');
    expect(moneyToInput(129950)).toBe('1299,50');
    expect(moneyToInput(129950, '.')).toBe('1299.50');
    expect(moneyToInput(null)).toBe('');
    expect(formatMoneyCsv(129950)).toBe('1299,50');
    expect(formatMoneyCsv(12900)).toBe('129,00');
  });
});
