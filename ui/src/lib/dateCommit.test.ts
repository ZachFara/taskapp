import { describe, expect, it, vi } from 'vitest';
import { dateCommit } from './dateCommit';

function setup(initial = '') {
  const node = document.createElement('div');
  const input = document.createElement('input');
  input.type = 'date';
  input.value = initial;
  node.append(input);
  document.body.append(node);
  const commit = vi.fn();
  const act = dateCommit(node, commit);
  return { input, commit, act, node };
}

describe('dateCommit', () => {
  it('does not save while typing, saves once on blur', () => {
    const { input, commit, node } = setup();
    input.value = '0002-01-01';
    input.dispatchEvent(new Event('input', { bubbles: true }));
    expect(commit).not.toHaveBeenCalled();
    input.value = '2026-12-03';
    node.dispatchEvent(new FocusEvent('focusout'));
    node.dispatchEvent(new FocusEvent('focusout'));
    expect(commit).toHaveBeenCalledOnce();
    expect(commit).toHaveBeenCalledWith('2026-12-03');
  });
  it('saves on Enter and on close, and a cleared field saves ""', () => {
    const { input, commit, node, act } = setup('2026-01-01');
    input.value = '';
    node.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter' }));
    expect(commit).toHaveBeenCalledWith('');
    input.value = '2026-02-02';
    act.destroy();
    expect(commit).toHaveBeenLastCalledWith('2026-02-02');
  });
  it('rejects years outside 1900-2999 and puts the saved value back', () => {
    const { input, commit, node } = setup('2026-01-01');
    for (const bad of ['0001-12-25', '1899-12-31', '3000-01-01']) {
      input.value = bad;
      node.dispatchEvent(new FocusEvent('focusout'));
      expect(input.value).toBe('2026-01-01');
    }
    expect(commit).not.toHaveBeenCalled();
    input.value = '1900-01-01';
    node.dispatchEvent(new FocusEvent('focusout'));
    expect(commit).toHaveBeenCalledWith('1900-01-01');
  });
  it('ignores an unchanged value', () => {
    const { commit, node } = setup('2026-01-01');
    node.dispatchEvent(new FocusEvent('focusout'));
    expect(commit).not.toHaveBeenCalled();
  });
});
