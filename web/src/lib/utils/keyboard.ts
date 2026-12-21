/** The key press belongs to a field or a dialog, not to the page. */
export function isTyping(target: EventTarget | null): boolean {
  const el = target as HTMLElement | null
  return !!el?.closest?.('input, textarea, select, [contenteditable="true"], dialog[open], [popover]')
}
