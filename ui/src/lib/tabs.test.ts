import { beforeEach, describe, expect, it, vi } from 'vitest';
import { closeTab, cycleTab, follow, home, jumpTab, launchRoute, openTab, setLaunchRoute, startRoute, switchTab, tabs } from './tabs.svelte';

const saved = () => JSON.parse(localStorage.getItem('cairn.tabs') ?? 'null');

beforeEach(() => {
  localStorage.clear();
  tabs.routes = ['/my'];
  tabs.active = 0;
});

describe('tabs', () => {
  it('opens a tab in the background, after the others', () => {
    expect(openTab('/issue/ABC-1')).toBe(1);
    expect(tabs).toEqual({ routes: ['/my', '/issue/ABC-1'], active: 0 });
  });

  it('switching returns the route to show, and the active tab follows navigation', () => {
    openTab('/inbox');
    expect(switchTab(1)).toBe('/inbox');
    follow('/view/3');
    expect(tabs).toEqual({ routes: ['/my', '/view/3'], active: 1 });
    expect(switchTab(5)).toBeNull();
    expect(tabs.active).toBe(1);
  });

  it('cycles both ways and wraps', () => {
    openTab('/a');
    openTab('/b');
    expect(cycleTab(1)).toBe('/a');
    expect(cycleTab(1)).toBe('/b');
    expect(cycleTab(1)).toBe('/my');
    expect(cycleTab(-1)).toBe('/b');
  });

  it('jumps by number; 9 is the last tab; a missing number does nothing', () => {
    ['/a', '/b', '/c'].forEach(openTab);
    expect(jumpTab(2)).toBe('/a');
    expect(jumpTab(9)).toBe('/c');
    expect(jumpTab(5)).toBeNull();
    expect(tabs.active).toBe(3);
  });

  it('closing the active tab shows its neighbour; closing a background one stays put', () => {
    ['/a', '/b'].forEach(openTab);
    switchTab(1);
    expect(closeTab()).toBe('/b');
    expect(tabs).toEqual({ routes: ['/my', '/b'], active: 1 });
    switchTab(1);
    expect(closeTab(0)).toBeNull();
    expect(tabs).toEqual({ routes: ['/b'], active: 0 });
  });

  it('closing the last tab is a no-op', () => {
    expect(closeTab()).toBeNull();
    expect(tabs).toEqual({ routes: ['/my'], active: 0 });
  });

  it('every change is saved', () => {
    openTab('/inbox');
    switchTab(1);
    expect(saved()).toEqual({ routes: ['/my', '/inbox'], active: 1 });
  });

  it('starts on the saved active tab when there are several, else where the window opened', () => {
    expect(startRoute('/')).toBe('/today');
    expect(startRoute('/cycles')).toBe('/cycles');
    openTab('/inbox');
    switchTab(1);
    expect(startRoute('/')).toBe('/inbox');
  });
});

describe('the launch page', () => {
  it('the window opening on / shows Today unless another page is chosen on this device', () => {
    expect(home('/')).toBe('/today');
    setLaunchRoute('/view/3');
    expect(home('/')).toBe('/view/3');
    expect(home('/cycles')).toBe('/cycles');
    expect(localStorage.getItem('cairn.launchPage')).toBe('/view/3');
  });

  it.each(['https://x.test', '//x.test', '/'])('ignores a saved choice that is not an app page: %s', (raw) => {
    localStorage.setItem('cairn.launchPage', raw);
    expect(launchRoute()).toBe('/today');
  });
});

describe('tabs restored after a restart', () => {
  const load = async () => {
    vi.resetModules();
    return (await import('./tabs.svelte')).tabs;
  };

  it('reads the saved tabs', async () => {
    localStorage.setItem('cairn.tabs', JSON.stringify({ routes: ['/my', '/inbox'], active: 1 }));
    expect(await load()).toEqual({ routes: ['/my', '/inbox'], active: 1 });
  });

  it.each([
    ['not JSON', '{'],
    ['an active index out of range', JSON.stringify({ routes: ['/my'], active: 4 })],
    ['a route that is not an app path', JSON.stringify({ routes: ['https://x.test'], active: 0 })],
    ['no tabs', JSON.stringify({ routes: [], active: 0 })],
  ])('falls back to one tab on %s', async (_name, raw) => {
    history.replaceState(null, '', '/pinned');
    localStorage.setItem('cairn.tabs', raw);
    expect(await load()).toEqual({ routes: ['/pinned'], active: 0 });
  });
});
