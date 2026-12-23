import { useState, type InputHTMLAttributes } from 'react';

interface DraftNumberProps extends Omit<
  InputHTMLAttributes<HTMLInputElement>,
  'type' | 'value' | 'onChange' | 'onBlur' | 'min' | 'max'
> {
  /** The value in use; `undefined` shows an empty field. */
  value: number | undefined;
  min: number;
  max: number;
  /** Applies each complete value during the typing too, for a view setting. */
  live?: boolean;
  /** Called with a value in the range that is not the value in use. */
  onCommit: (value: number) => void;
}

/** The number of `text`, or `null` when it is empty or outside the range. */
export function draftValue(text: string, min: number, max: number): number | null {
  const value = Number(text.trim().replace('−', '-'));
  return text.trim() !== '' && Number.isFinite(value) && value >= min && value <= max ? value : null;
}

/**
 * A number field with a draft text (FR-SET-001): the user can clear it and
 * type a value step by step, also a negative one. The value applies when
 * the field loses the focus or at Enter. A text that is not a value in the
 * range is not applied: the field then shows the value in use again.
 */
export default function DraftNumber({ value, min, max, live, onCommit, ...input }: DraftNumberProps) {
  const [draft, setDraft] = useState<string | null>(null);
  const apply = (text: string) => {
    const next = draftValue(text, min, max);
    if (next !== null && next !== value) onCommit(next);
  };
  return (
    <input
      {...input}
      type="number"
      min={min}
      max={max}
      value={draft ?? (value === undefined ? '' : String(value))}
      aria-invalid={draft !== null && draftValue(draft, min, max) === null}
      onKeyDown={(event) => {
        if (event.key !== 'Enter' || draft === null) return;
        apply(draft);
        setDraft(null);
      }}
      onChange={(event) => {
        setDraft(event.target.value);
        if (live) apply(event.target.value);
      }}
      onBlur={(event) => {
        if (draft !== null) apply(event.target.value);
        setDraft(null);
      }}
    />
  );
}
