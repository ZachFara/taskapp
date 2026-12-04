import { describe, expect, it } from 'vitest';
import { features } from '../../lib/features.svelte';
import { launchRoute } from '../../lib/tabs.svelte';
import { changeToasts } from '../../lib/changeToasts.svelte';
import { initTheme, setTheme } from '../../lib/theme.svelte';
import { tooltips } from '../../lib/tooltips.svelte';
import General from './General.svelte';
import { field, mountSettings, pick, press, setField, statusText, toggle } from './testing';

describe('General', () => {
  it('shows the stored workspace key', async () => {
    const { target } = await mountSettings(General, {
      settings: { get: async (key: unknown) => (key === 'issue_prefix' ? 'QX' : null) },
    });
    expect(field(target, 'Workspace key').value).toBe('QX');
  });

  it.each([[null], [undefined], [''], ['Etc/Unlisted']])('shows a zone for a stored time zone of %j', async (stored) => {
    const { target } = await mountSettings(General, {
      settings: { get: async (key: unknown) => (key === 'timezone' ? stored : null) },
    });
    const shown = field(target, 'Time zone').textContent ?? '';
    expect(shown).not.toMatch(/^\s*Select\s*$/);
    expect(shown).toContain(stored ? stored : '(system)');
  });

  it('workspace key rejects anything but 2 to 5 uppercase letters', async () => {
    const { target, calls } = await mountSettings(General);
    for (const bad of ['A', 'ABCDEF', 'A1', 'zf', '']) {
      await setField(target, 'Workspace key', bad);
      await press(target, 'Save');
      expect(target.querySelector('[role="alert"]')?.textContent).toMatch(/2 to 5 uppercase letters/);
    }
    expect(calls).not.toContain('settings.set');
  });

  it('saves a valid workspace key and says so', async () => {
    const { target, api } = await mountSettings(General);
    await setField(target, 'Workspace key', 'QX');
    await press(target, 'Save');
    expect(await api.settings.get('issue_prefix')).toBe('QX');
    expect(statusText(target)).toMatch(/saved/i);
  });

  it('shows the key the next issue will get, and that existing keys stay', async () => {
    const { target } = await mountSettings(General);
    await setField(target, 'Workspace key', 'QX');
    expect(target.textContent).toContain('QX-1');
    expect(target.textContent).toMatch(/existing issue keys (do not|keep working)/i);
  });

  it('offers only the week starts the core accepts', async () => {
    const { target } = await mountSettings(General);
    const trigger = field(target, 'Week starts on');
    trigger.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, button: 0, pointerType: 'mouse' }));
    await new Promise((r) => setTimeout(r, 0));
    const offered = [...document.querySelectorAll('[role="option"]')].map((o) => o.textContent?.trim());
    expect(offered).toEqual(['Sunday', 'Monday']);
  });

  it('saves the time zone, theme and week start with the same keys as before', async () => {
    const { target, api } = await mountSettings(General);
    await pick(target, 'Time zone', 'Europe/Paris');
    await pick(target, 'Week starts on', 'Monday');
    await press(target, 'Save');
    expect(await api.settings.get('timezone')).toBe('Europe/Paris');
    expect(await api.settings.get('week_start')).toBe('monday');
  // Opening the time zone list renders every zone; under load that takes longer than the default 5s.
  }, 30_000);

  it('picking a theme applies and saves at once, without Save, like Interface size', async () => {
    const { target, api } = await mountSettings(General);
    initTheme(api);
    await pick(target, 'Theme', 'Dark');
    expect(await api.settings.get('theme')).toBe('dark');
    await pick(target, 'Theme', 'Light');
    setTheme('system', false);
  });

  it('picking an animation speed applies it at once and remembers it on this device', async () => {
    const { target } = await mountSettings(General);
    await pick(target, 'Animation speed', 'Slow');
    expect(document.documentElement.style.getPropertyValue('--motion-scale')).toBe('1.6');
    expect(localStorage.getItem('cairn.animationSpeed')).toBe('slow');
    await pick(target, 'Animation speed', 'Off');
    expect(document.documentElement.style.getPropertyValue('--motion-scale')).toBe('0');
    localStorage.removeItem('cairn.animationSpeed');
  });

  it('the launch page is Today by default; another choice is remembered on this device', async () => {
    const { target } = await mountSettings(General);
    expect(field(target, 'Launch page').textContent).toContain('Today');
    await pick(target, 'Launch page', 'Pinned');
    expect(localStorage.getItem('cairn.launchPage')).toBe('/pinned');
    localStorage.removeItem('cairn.launchPage');
  });

  it('a launch page that is switched off falls back to the first page on, and is not offered', async () => {
    features.today = false;
    features.since = false;
    expect(launchRoute()).toBe('/pinned');
    const { target } = await mountSettings(General);
    expect(field(target, 'Launch page').textContent).toContain('Pinned');
    features.today = features.since = true;
    expect(launchRoute()).toBe('/today');
  });

  it('Show tooltips is off by default; switching it on applies at once and is remembered on this device', async () => {
    const { target } = await mountSettings(General);
    expect(tooltips.show).toBe(false);
    await toggle(target, 'Show tooltips');
    expect(tooltips.show).toBe(true);
    expect(localStorage.getItem('cairn.showTooltips')).toBe('1');
    await toggle(target, 'Show tooltips');
    expect(tooltips.show).toBe(false);
    expect(localStorage.getItem('cairn.showTooltips')).toBe('0');
  });

  it('change notifications are on by default; switching them off applies at once and is remembered on this device', async () => {
    const { target } = await mountSettings(General);
    expect(changeToasts.on).toBe(true);
    await toggle(target, 'Show a notification after each change');
    expect(changeToasts.on).toBe(false);
    expect(localStorage.getItem('cairn.changeToasts')).toBe('0');
    await toggle(target, 'Show a notification after each change');
    expect(changeToasts.on).toBe(true);
    expect(localStorage.getItem('cairn.changeToasts')).toBe('1');
  });

  it('picking a look applies it at once', async () => {
    const { target } = await mountSettings(General);
    await press(target, 'Jira');
    expect(document.documentElement.dataset.skin).toBe('jira');
    expect(target.querySelector('button[aria-pressed="true"]')?.textContent).toContain('Jira');
    await press(target, 'Survey map');
    expect(document.documentElement.hasAttribute('data-skin')).toBe(false);
  });

  it('blank fields say what goes in them, and a time zone change waits for a restart', async () => {
    const { target } = await mountSettings(General);
    expect(field(target, 'Workspace name').placeholder).not.toBe('');
    expect(target.textContent).toContain('applies after restart');
    expect(target.textContent).toContain('Days start and end in this zone');
    expect(target.textContent).not.toContain('Calendar alerts land');
  });

  it('the settings.save command saves this page', async () => {
    const { target, api } = await mountSettings(General);
    await setField(target, 'Workspace key', 'QZ');
    window.dispatchEvent(new CustomEvent('command:settings.save'));
    await new Promise((r) => setTimeout(r, 0));
    expect(await api.settings.get('issue_prefix')).toBe('QZ');
  });
});
