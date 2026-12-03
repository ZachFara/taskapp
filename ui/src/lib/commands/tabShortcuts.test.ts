import { describe, expect, it } from 'vitest';
import { commandById, keysOf } from './registry';
import './defs/tab/next';
import './defs/tab/previous';

// macOS reserves ⌘Tab for the app switcher, so no tab command may use it.
describe('tab shortcuts', () => {
  it('next and previous tab do not use the reserved ⌘Tab chord', () => {
    expect(keysOf(commandById('tab.next')!)).not.toContain('mod+tab');
    expect(keysOf(commandById('tab.previous')!)).not.toContain('mod+shift+tab');
  });

  it('next and previous tab keep their ⌘⇧] and ⌘⇧[ chords', () => {
    expect(keysOf(commandById('tab.next')!)).toContain('mod+}');
    expect(keysOf(commandById('tab.previous')!)).toContain('mod+{');
  });
});
