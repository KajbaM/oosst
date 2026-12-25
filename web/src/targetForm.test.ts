import { describe, expect, it } from 'vitest';
import { addRing, applyForm, fieldNumber, formFields } from './targetForm';

const document = {
  schema: 'oosst.target.v1',
  id: 'custom_x',
  name: 'Club',
  card: { width_mm: 170, height_mm: 170, min_visible_mm: 170 },
  rings: [
    { score: 10, diameter_mm: 11.5 },
    { score: 9, diameter_mm: 27.5 },
  ],
  black: { diameter_mm: 59.5, covers: 'rings 7-10' },
  inner_ten: { rule: 'touch', reference_diameter_mm: 5 },
  default_projectile_diameter_mm: 4.5,
  gauging: 'outward',
  decimal: { model: 'per_band' },
  detection_reference: { feature: 'black_disk', diameter_mm: 59.5 },
};

describe('FR-SCO-008 target editor form', () => {
  it('fr_sco_008_form_fields_come_from_the_document', () => {
    expect(formFields(document)).toEqual({
      name: 'Club',
      card_width_mm: '170',
      card_height_mm: '170',
      black_diameter_mm: '59.5',
      inner_ten_mm: '5',
      projectile_mm: '4.5',
      gauging: 'outward',
      rings: [
        { score: '10', diameter_mm: '11.5' },
        { score: '9', diameter_mm: '27.5' },
      ],
    });
  });

  it('fr_sco_008_apply_keeps_other_fields_and_moves_the_detection_reference', () => {
    const fields = { ...formFields(document), black_diameter_mm: '60', name: 'Club 2' };
    const next = applyForm(document, fields);
    expect(next.name).toBe('Club 2');
    expect(next.black).toEqual({ diameter_mm: 60, covers: 'rings 7-10' });
    expect(next.detection_reference).toEqual({ feature: 'black_disk', diameter_mm: 60 });
    expect(next.decimal).toEqual({ model: 'per_band' });
    expect(next.card).toEqual({ width_mm: 170, height_mm: 170, min_visible_mm: 170 });
    // A text that is not a number stays text, so the core refuses it.
    expect(applyForm(document, { ...fields, projectile_mm: 'abc' }).default_projectile_diameter_mm).toBe(
      'abc',
    );
  });

  it('fr_sco_008_a_decimal_comma_is_a_number', () => {
    expect(fieldNumber('11,5')).toBe(11.5);
    expect(fieldNumber(' 11. ')).toBe(11);
    // Two separators are not a number, so the core refuses the text.
    expect(fieldNumber('1.000,5')).toBe('1.000,5');
    expect(fieldNumber('1,2,3')).toBe('1,2,3');
    expect(fieldNumber('')).toBe('');
  });

  it('fr_sco_008_an_inner_ten_from_the_decimal_score_keeps_no_diameter', () => {
    const inner_ten = { rule: 'decimal_threshold', threshold_tenths: 104 };
    const fields = formFields({ ...document, inner_ten });
    expect(fields.inner_ten_mm).toBe('');
    expect(applyForm({ ...document, inner_ten }, { ...fields, name: 'Club 2' }).inner_ten).toEqual(inner_ten);
  });

  it('fr_sco_008_ring_add_and_remove', () => {
    const rings = addRing(formFields(document).rings);
    expect(rings.at(-1)).toEqual({ score: '8', diameter_mm: '33' });
    expect(applyForm(document, { ...formFields(document), rings: rings.slice(1) }).rings).toEqual([
      { score: 9, diameter_mm: 27.5 },
      { score: 8, diameter_mm: 33 },
    ]);
  });
});
