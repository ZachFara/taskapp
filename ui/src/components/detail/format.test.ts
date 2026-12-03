import { describe, expect, it } from 'vitest';
import { clock, dateTime, humanDate, when } from './format';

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

describe('when', () => {
  const now = new Date('2026-12-03T02:30:00Z'); // 8:30 PM Dec 2 in Chicago
  const tz = 'America/Chicago';
  it('is_relative_under_an_hour', () => {
    expect(when('2026-12-03T02:29:40Z', tz, { now })).toBe('Just now');
    expect(when('2026-12-03T02:22:00Z', tz, { now })).toBe('8 min ago');
  });
  it('names_today_and_yesterday_in_the_zone_not_utc', () => {
    expect(when('2026-12-03T01:27:00Z', tz, { now })).toBe('Today, 7:27 PM');
    expect(when('2026-12-02T03:00:00Z', tz, { now })).toBe('Yesterday, 9:00 PM');
  });
  it('older_is_month_day_and_time', () => expect(when('2026-11-28T16:12:00Z', tz, { now })).toBe('Nov 28, 10:12 AM'));
  it('follows_a_24_hour_clock', () => {
    expect(when('2026-12-03T01:27:00Z', tz, { now, hour12: false })).toBe('Today, 19:27');
    expect(dateTime('2026-12-01T18:03:00Z', tz, { hour12: false })).toBe('Dec 1, 2026, 12:03');
  });
});

describe('clock', () => {
  it('reads_wall_clock_text_in_the_system_style', () => {
    expect(clock('09:30', true)).toBe('9:30 AM');
    expect(clock('21:05', false)).toBe('21:05');
  });
});
