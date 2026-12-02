// "Show a notification after each change": on until turned off. Per device, like the tooltip choice.
const KEY = 'cairn.changeToasts';

function read(): boolean {
  try {
    return localStorage.getItem(KEY) !== '0';
  } catch {
    return true;
  }
}

export const changeToasts = $state<{ on: boolean }>({ on: read() });

export function setChangeToasts(on: boolean) {
  changeToasts.on = on;
  try {
    localStorage.setItem(KEY, on ? '1' : '0');
  } catch {
    // Not remembered without storage; the choice still applies.
  }
}
