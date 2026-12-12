/**
 * Hides the browser's own right-click menu (Back, Refresh, Print...), which
 * makes no sense in a desktop app. Text fields keep it, for cut/copy/paste.
 */
export function blockBrowserContextMenu(event: MouseEvent) {
  const target = event.target;
  if (target instanceof HTMLElement && target.closest("input, textarea, [contenteditable]")) {
    return;
  }
  event.preventDefault();
}
