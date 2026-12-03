import { isDate } from '../components/detail/format';

/**
 * Wrap a date TextInput: `commit` runs on blur, Enter, or when the editor goes away, only if the value changed and
 * is a whole date (or cleared). A half-typed date reports '' with badInput set, which must not clear the field.
 */
export function dateCommit(node: HTMLElement, commit: (v: string) => void) {
  const input = () => node.querySelector('input');
  let last = input()?.value ?? '';
  const flush = () => {
    const el = input();
    if (!el || el.validity.badInput || el.value === last || !isDate(el.value)) return;
    last = el.value;
    commit(el.value);
  };
  const key = (e: KeyboardEvent) => e.key === 'Enter' && flush();
  node.addEventListener('focusout', flush);
  node.addEventListener('keydown', key);
  return {
    update: (c: (v: string) => void) => (commit = c),
    destroy() {
      flush();
      node.removeEventListener('focusout', flush);
      node.removeEventListener('keydown', key);
    },
  };
}
