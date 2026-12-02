import { describe, expect, it } from 'vitest';
import { dateTime, humanDate } from './format';

describe('humanDate', () => {
  const now = new Date(2026, 10, 22);
  it('drops_the_year_when_it_is_this_year', () => expect(humanDate('2026-12-10', now)).toBe('Dec 10'));
  it('keeps_the_year_otherwise', () => expect(humanDate('2027-12-10', now)).toBe('Dec 10, 2027'));
  it('has_a_fallback_for_nothing', () => expect(humanDate(null, now, 'Set start')).toBe('Set start'));
});

describe('priority names', () => {
  it('backend 1 is Urgent, 4 is Low, and the glyph counts the other way', async () => {
    const f = (await import('./format')) as Record<string, any>;
    expect(f.PRIORITIES.slice(0, 2)).toEqual(['No priority', 'Urgent']);
    expect(f.PRIORITIES[4]).toBe('Low');
    expect([0, 1, 4].map(f.priorityGlyph)).toEqual([0, 4, 1]);
  });
});

describe('dateTime', () => {
  const iso = '2026-12-01T18:03:25.963448Z';
  it('shows_date_and_time_in_the_given_zone', () => expect(dateTime(iso, 'America/Chicago')).toBe('Dec 1, 2026, 12:03 PM'));
  it('hover_form_has_seconds', () => expect(dateTime(iso, 'America/Chicago', { seconds: true })).toBe('Dec 1, 2026, 12:03:25 PM'));
  it('compact_drops_the_current_year_only', () => {
    expect(dateTime(iso, 'UTC', { compact: true, now: new Date(2026, 5, 1) })).toBe('Dec 1, 6:03 PM');
    expect(dateTime(iso, 'UTC', { compact: true, now: new Date(2027, 5, 1) })).toBe('Dec 1, 2026, 6:03 PM');
  });
  it('uses_the_zone_for_the_day', () => expect(dateTime('2026-12-01T03:30:00Z', 'America/Chicago')).toBe('Nov 30, 2026, 9:30 PM'));
});
