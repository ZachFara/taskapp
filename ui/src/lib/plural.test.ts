import { expect, it } from 'vitest';
import { plural } from './plural';

it('uses the singular only for exactly one', () => {
  expect([0, 1, 2].map((n) => plural(n, 'day'))).toEqual(['0 days', '1 day', '2 days']);
});
