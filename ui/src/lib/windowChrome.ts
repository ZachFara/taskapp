// The native window: its title, closing it, and the Dock badge. In a browser (mock or http mode) there is no native
// window, so the title goes to the tab and the rest does nothing.
const native = () => '__TAURI_INTERNALS__' in window;
const win = async () => (await import('@tauri-apps/api/window')).getCurrentWindow();

export function setWindowTitle(title: string) {
  document.title = title;
  if (native()) void win().then((w) => w.setTitle(title)).catch(() => {});
}

export function closeWindow() {
  if (native()) void win().then((w) => w.close()).catch(() => {});
}

/** 0 clears the badge. */
export function setDockBadge(n: number) {
  if (native()) void win().then((w) => w.setBadgeCount(n || undefined)).catch(() => {});
}
