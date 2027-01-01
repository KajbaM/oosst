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

/** `value` with `digits` decimals. A value that rounds to zero has no minus sign. */
export function fixed(value: number, digits: number): string {
  const text = value.toFixed(digits);
  return Number(text) === 0 ? text.replace('-', '') : text;
}

/** A direction in whole degrees, 0 to 359: 359.7 is at 12 o'clock, so it shows as 0. */
export function directionText(degrees: number): string {
  return String(Math.round(degrees) % 360);
}
