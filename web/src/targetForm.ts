/**
 * Form mapping of the target editor (FR-SCO-008, docs/07 §3). The editor
 * holds the whole target document; the form edits a fixed set of fields
 * and keeps every other field. The core validates the result
 * (`validate_target_json`).
 */

import { decimalValue } from './decimalText';

export type TargetDocument = Record<string, unknown>;

export interface TargetFormFields {
  name: string;
  card_width_mm: string;
  card_height_mm: string;
  black_diameter_mm: string;
  inner_ten_mm: string;
  projectile_mm: string;
  gauging: string;
  rings: { score: string; diameter_mm: string }[];
}

const object = (value: unknown): Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value)
    ? (value as Record<string, unknown>)
    : {};
const text = (value: unknown) =>
  typeof value === 'number' || typeof value === 'string' ? String(value) : '';

/** The form fields of a document. */
export function formFields(document: TargetDocument): TargetFormFields {
  const card = object(document.card);
  const rings = Array.isArray(document.rings) ? document.rings.map(object) : [];
  return {
    name: text(document.name),
    card_width_mm: text(card.width_mm),
    card_height_mm: text(card.height_mm),
    black_diameter_mm: text(object(document.black).diameter_mm),
    inner_ten_mm: text(object(document.inner_ten).reference_diameter_mm),
    projectile_mm: text(document.default_projectile_diameter_mm),
    gauging: text(document.gauging),
    rings: rings.map((ring) => ({ score: text(ring.score), diameter_mm: text(ring.diameter_mm) })),
  };
}

/** A number of a field; a text that is not a number stays as text, so the core refuses it. */
export function fieldNumber(field: string): number | string {
  return decimalValue(field) ?? field;
}

/** The inner ten with the form field applied. A `decimal_threshold` inner ten has no diameter. */
function innerTen(document: TargetDocument, field: string): Record<string, unknown> {
  const inner = object(document.inner_ten);
  if (inner.rule === 'decimal_threshold' && field.trim() === '') {
    const { reference_diameter_mm: _, ...rest } = inner;
    return rest;
  }
  return { ...inner, reference_diameter_mm: fieldNumber(field) };
}

/**
 * The document with the form fields applied. Other fields stay. The
 * `black_disk` detection reference follows the black diameter.
 */
export function applyForm(document: TargetDocument, fields: TargetFormFields): TargetDocument {
  const black = fieldNumber(fields.black_diameter_mm);
  const reference = object(document.detection_reference);
  return {
    ...document,
    name: fields.name,
    card: {
      ...object(document.card),
      width_mm: fieldNumber(fields.card_width_mm),
      height_mm: fieldNumber(fields.card_height_mm),
    },
    black: { ...object(document.black), diameter_mm: black },
    inner_ten: innerTen(document, fields.inner_ten_mm),
    default_projectile_diameter_mm: fieldNumber(fields.projectile_mm),
    gauging: fields.gauging,
    rings: fields.rings.map((ring) => ({
      score: fieldNumber(ring.score),
      diameter_mm: fieldNumber(ring.diameter_mm),
    })),
    ...(reference.feature === 'black_disk'
      ? { detection_reference: { ...reference, diameter_mm: black } }
      : {}),
  };
}

/** The ring list with a new ring after the last one (one score less, a larger diameter). */
export function addRing(rings: TargetFormFields['rings']): TargetFormFields['rings'] {
  const last = rings.at(-1);
  const score = last ? Number(last.score) - 1 : 10;
  const diameter = last ? Number(last.diameter_mm) * 1.2 : 10;
  return [
    ...rings,
    {
      score: Number.isFinite(score) ? String(score) : '',
      diameter_mm: Number.isFinite(diameter) ? String(Math.round(diameter * 10) / 10) : '',
    },
  ];
}
