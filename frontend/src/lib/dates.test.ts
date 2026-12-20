import { describe, expect, it } from 'vitest';
import { addDays, daysBetween, daysUntil, formatDate, isValidDate, isValidRecurringDate, nextOccurrence, today, turningAge } from './dates';

describe('dates', () => {
  it('today uses Europe/Prague (midnight rollover)', () => {
    // 2026-12-20T23:30Z is already 21 Dec in Prague (UTC+1)
    expect(today(new Date('2026-12-20T23:30:00Z'))).toBe('2026-12-21');
    expect(today(new Date('2026-07-01T22:30:00Z'))).toBe('2026-07-02');
    expect(today(new Date('2026-12-20T12:00:00Z'))).toBe('2026-12-20');
  });
  it('counts days across DST changes exactly', () => {
    expect(daysBetween('2026-03-28', '2026-03-30')).toBe(2);
    expect(daysUntil('2026-12-24', '2026-12-20')).toBe(4);
    expect(daysUntil('2026-12-19', '2026-12-20')).toBe(-1);
    expect(addDays('2026-12-31', 1)).toBe('2027-01-01');
  });
  it('validates calendar dates', () => {
    expect(isValidDate('2024-02-29')).toBe(true);
    expect(isValidDate('2026-02-29')).toBe(false);
    expect(isValidRecurringDate('--02-29')).toBe(true);
    expect(isValidRecurringDate('--13-01')).toBe(false);
  });
  it('finds next birthday occurrence and age', () => {
    expect(nextOccurrence('1990-12-24', '2026-12-20')).toBe('2026-12-24');
    expect(nextOccurrence('1990-12-19', '2026-12-20')).toBe('2027-12-19');
    expect(nextOccurrence('--03-05', '2026-12-20')).toBe('2027-03-05');
    expect(nextOccurrence('2000-02-29', '2026-12-20')).toBe('2028-02-29');
    expect(turningAge('1990-12-24', '2026-12-20')).toBe(36);
    expect(turningAge('--12-24', '2026-12-20')).toBeNull();
  });
  it('formats Czech dates', () => {
    expect(formatDate('2026-12-24', 'cs').replace(/\s/g, '')).toBe('24.12.2026');
    expect(formatDate(null)).toBe('–');
    expect(formatDate('--12-24', 'cs').replace(/\s/g, '')).toBe('24.12.');
  });
});

import { monthDayToInput, parseMonthDay } from './dates';

describe('month/day input', () => {
  it('parses Czech and ISO-like forms', () => {
    expect(parseMonthDay('24. 12.')).toBe('--12-24');
    expect(parseMonthDay('4.1')).toBe('--01-04');
    expect(parseMonthDay('29/2')).toBe('--02-29');
    expect(parseMonthDay('31. 4.')).toBeNull();
    expect(parseMonthDay('abc')).toBeNull();
    expect(monthDayToInput('--12-24')).toBe('24. 12.');
    expect(monthDayToInput(null)).toBe('');
  });
});
