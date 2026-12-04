import { isDate } from '../components/detail/format';

/**
 * Wrap a date TextInput: `commit` runs on blur, Enter, or when the editor goes away, only if the value changed and
 * is a whole date (or cleared) in 1900-2999; any other year puts the saved value back. A half-typed date reports '' with badInput set, which must not clear the field.
 */
export function dateCommit(node: HTMLElement, commit: (v: string) => void) {
  const input = () => node.querySelector('input');
  let last = input()?.value ?? '';
  const flush = () => {
    const el = input();
    if (!el || el.validity.badInput || el.value === last || !isDate(el.value)) return;
    const year = Number(el.value.slice(0, 4));
    if (el.value && (year < 1900 || year > 2999)) return void (el.value = last);
    last = el.value;
    commit(el.value);
  };
  const key = (e: KeyboardEvent) => e.key === 'Enter' && flush();
  // What the field held when editing started, so a rejected year goes back to it even after a button changed the value.
  const start = () => (last = input()?.value ?? last);
  node.addEventListener('focusin', start);
  node.addEventListener('focusout', flush);
  node.addEventListener('keydown', key);
  return {
    update: (c: (v: string) => void) => (commit = c),
    destroy() {
      flush();
      node.removeEventListener('focusin', start);
      node.removeEventListener('focusout', flush);
      node.removeEventListener('keydown', key);
    },
  };
}
