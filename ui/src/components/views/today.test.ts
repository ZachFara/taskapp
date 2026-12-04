import { afterEach, describe, expect, it, vi } from 'vitest';
import { createMockApi } from '../../lib/api.mock';
import { setApi } from '../../lib/api';

afterEach(() => vi.useRealTimers());

describe('workspaceToday', () => {
  it('is_the_workspace_day_and_rolls_over_at_midnight', async () => {
    vi.useFakeTimers({ toFake: ['setInterval', 'Date'] });
    vi.setSystemTime(new Date('2026-12-03T05:58:00Z')); // 11:58 PM Dec 2 in Chicago, already Dec 3 in UTC
    const api = createMockApi();
    await api.workspace.setup('Cairn', 'ABC', 'America/Chicago');
    setApi(api);
    const { workspaceToday } = await import('./today.svelte');
    workspaceToday();
    await vi.waitFor(() => expect(workspaceToday()).toBe('2026-12-02'));
    vi.advanceTimersByTime(3 * 60_000);
    expect(workspaceToday()).toBe('2026-12-03');
  });
});
