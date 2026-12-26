/**
 * Copies `text` and tells if it worked (FR-UI-014). A browser has
 * `navigator.clipboard` only on HTTPS and on this computer. A station on the
 * local network uses HTTP, so the copy command of a selected text field is
 * the second method.
 */
export async function copyText(text: string): Promise<boolean> {
  if (navigator.clipboard) {
    try {
      await navigator.clipboard.writeText(text);
      return true;
    } catch {
      return false;
    }
  }
  const focused = document.activeElement;
  const field = document.createElement('textarea');
  field.value = text;
  field.readOnly = true;
  field.className = 'copy-source';
  document.body.append(field);
  field.select();
  // The method is deprecated, but no other method exists without HTTPS.
  const copied = document.execCommand('copy');
  field.remove();
  if (focused instanceof HTMLElement) focused.focus();
  return copied;
}
