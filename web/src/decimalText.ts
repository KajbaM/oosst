/**
 * The number of a typed text, or `null` when the text is not a number. A
 * decimal comma is correct too (FR-SCO-008, FR-MOD-005): the decimal keypad
 * of a phone or tablet has only the separator of its region.
 */
export function decimalValue(text: string): number | null {
  const trimmed = text.trim().replace(/^([^,.]*),([^,.]*)$/, '$1.$2');
  const value = Number(trimmed);
  return trimmed !== '' && Number.isFinite(value) ? value : null;
}
