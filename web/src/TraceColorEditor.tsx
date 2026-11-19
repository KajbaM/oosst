import { useEffect, useId, useMemo, useState } from 'react';
import { Plus, Trash2 } from 'lucide-react';
import { cvd_palette_json } from '../pkg/oosst_wasm';
import type { TraceColors } from './displayPreferences';
import { t } from './i18n';

interface Props {
  /** The saved custom colours (`display.trace_colors`). */
  value: TraceColors;
  /** The colour-vision-safe palette is on (`display.palette`). */
  cvd: boolean;
  /** Saves the colours. The core validates them and throws when they are not valid. */
  onChange: (next: TraceColors) => void;
}

interface DraftInterval {
  begin: string;
  end: string;
  color: string;
}

interface Draft {
  before: string;
  after: string;
  intervals: DraftInterval[];
}

const toDraft = (colors: TraceColors): Draft => ({
  before: colors.before,
  after: colors.after,
  intervals: colors.intervals.map((interval) => ({
    begin: String(interval.begin_ms),
    end: String(interval.end_ms),
    color: interval.color,
  })),
});

function toColors(draft: Draft): TraceColors {
  const milliseconds = (text: string) => {
    const value = Number(text);
    if (text.trim() === '' || !Number.isInteger(value)) throw new Error(t('traceColors.notInteger'));
    return value;
  };
  return {
    before: draft.before,
    after: draft.after,
    intervals: draft.intervals.map((interval) => ({
      begin_ms: milliseconds(interval.begin),
      end_ms: milliseconds(interval.end),
      color: interval.color,
    })),
  };
}

/**
 * Editor of the custom colour intervals (FR-PAR-002, docs/13 §10.2). Each
 * change saves the colours at once. A change that is not valid stays in the
 * editor with the message, and the saved colours do not change.
 */
export default function TraceColorEditor({ value, cvd, onChange }: Props) {
  const saved = JSON.stringify(value);
  const [draft, setDraft] = useState(() => toDraft(value));
  const [error, setError] = useState('');
  const paletteId = useId();
  const palette = useMemo(() => JSON.parse(cvd_palette_json()) as string[], []);
  useEffect(() => {
    setDraft(toDraft(JSON.parse(saved) as TraceColors));
    setError('');
  }, [saved]);

  function change(next: Draft) {
    setDraft(next);
    try {
      onChange(toColors(next));
      setError('');
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    }
  }
  const patchInterval = (index: number, patch: Partial<DraftInterval>) =>
    change({
      ...draft,
      intervals: draft.intervals.map((interval, item) =>
        item === index ? { ...interval, ...patch } : interval,
      ),
    });
  const colorList = cvd ? paletteId : undefined;

  return (
    <fieldset className="trace-color-editor" data-setting-key="display.trace_colors">
      <legend>{t('traceColors.title')}</legend>
      <p className="trace-color-help">{t('traceColors.help')}</p>
      {cvd && <p className="trace-color-help">{t('traceColors.cvdHelp')}</p>}
      {cvd && (
        <datalist id={paletteId}>
          {palette.map((color) => (
            <option key={color} value={color} />
          ))}
        </datalist>
      )}
      <div className="trace-color-ends">
        <label>
          {t('traceColors.before')}
          <input
            aria-label={t('traceColors.before')}
            type="color"
            list={colorList}
            value={draft.before}
            onChange={(event) => change({ ...draft, before: event.target.value })}
          />
        </label>
        <label>
          {t('traceColors.after')}
          <input
            aria-label={t('traceColors.after')}
            type="color"
            list={colorList}
            value={draft.after}
            onChange={(event) => change({ ...draft, after: event.target.value })}
          />
        </label>
      </div>
      {draft.intervals.length === 0 && <p className="trace-color-help">{t('traceColors.empty')}</p>}
      {draft.intervals.map((interval, index) => {
        const number = index + 1;
        return (
          <div className="trace-color-interval" key={index} data-interval={index}>
            <label>
              {t('traceColors.begin')}
              <input
                aria-label={t('traceColors.beginLabel', { index: number })}
                type="number"
                step="10"
                value={interval.begin}
                onChange={(event) => patchInterval(index, { begin: event.target.value })}
              />
            </label>
            <label>
              {t('traceColors.end')}
              <input
                aria-label={t('traceColors.endLabel', { index: number })}
                type="number"
                step="10"
                value={interval.end}
                onChange={(event) => patchInterval(index, { end: event.target.value })}
              />
            </label>
            <input
              aria-label={t('traceColors.colorLabel', { index: number })}
              type="color"
              list={colorList}
              value={interval.color}
              onChange={(event) => patchInterval(index, { color: event.target.value })}
            />
            <button
              type="button"
              className="icon-button"
              aria-label={t('traceColors.removeLabel', { index: number })}
              title={t('traceColors.removeLabel', { index: number })}
              onClick={() =>
                change({ ...draft, intervals: draft.intervals.filter((_, item) => item !== index) })
              }
            >
              <Trash2 size={14} />
            </button>
          </div>
        );
      })}
      <button
        type="button"
        className="button button-secondary"
        onClick={() =>
          change({
            ...draft,
            intervals: [...draft.intervals, { begin: '-300', end: '0', color: draft.after }],
          })
        }
      >
        <Plus size={14} /> {t('traceColors.add')}
      </button>
      {error && (
        <div className="settings-warning" role="alert">
          {error}
        </div>
      )}
    </fieldset>
  );
}
