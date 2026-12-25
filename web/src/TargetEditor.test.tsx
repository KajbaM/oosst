import { act, useState } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { NumberText } from './TargetEditor';
import { applyForm, formFields, type TargetDocument } from './targetForm';
import { typeText } from './testInput';

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

describe('FR-SCO-008 number fields of the target editor', () => {
  let container: HTMLDivElement;
  let root: Root;
  let document_: TargetDocument;

  function Field() {
    const [target, setTarget] = useState<TargetDocument>({ rings: [{ score: 10, diameter_mm: 11 }] });
    document_ = target;
    const fields = formFields(target);
    return (
      <NumberText
        value={fields.rings[0].diameter_mm}
        onChange={(text) =>
          setTarget(applyForm(target, { ...fields, rings: [{ ...fields.rings[0], diameter_mm: text }] }))
        }
      />
    );
  }

  beforeEach(() => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    container = document.createElement('div');
    document.body.append(container);
    root = createRoot(container);
    act(() => root.render(<Field />));
  });

  afterEach(() => {
    act(() => root.unmount());
    container.remove();
  });

  const diameter = () => (document_.rings as { diameter_mm: unknown }[])[0].diameter_mm;

  it('fr_sco_008_takes_a_decimal_typed_key_by_key', () => {
    const input = container.querySelector('input')!;
    // Each key adds one character to the text that the field shows.
    typeText(input, '');
    for (const key of '0.50') typeText(input, input.value + key);
    expect(input.value).toBe('0.50');
    expect(diameter()).toBe(0.5);
  });

  it('fr_sco_008_keeps_a_text_that_is_not_a_number_for_the_core_to_refuse', () => {
    const input = container.querySelector('input')!;
    typeText(input, '1.5.2');
    expect(input.value).toBe('1.5.2');
    expect(diameter()).toBe('1.5.2');
  });

  it('fr_sco_008_keeps_a_typed_decimal_comma_and_gives_the_number', () => {
    const input = container.querySelector('input')!;
    typeText(input, '11,');
    expect(input.value).toBe('11,');
    typeText(input, '11,5');
    expect(input.value).toBe('11,5');
    expect(diameter()).toBe(11.5);
  });
});
