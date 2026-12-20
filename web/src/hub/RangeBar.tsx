import { useEffect, useState } from 'react';
import { errorMessage, requestJson } from '../api';
import { t, type MessageKey } from '../i18n';
import type { PresetSummary } from '../types';
import {
  parseRangeAnswer,
  RANGE_COMMANDS,
  rangeBody,
  type RangeCommandName,
  type RangeResult,
} from './rangeModel';

/**
 * The range bar of the hub view (FR-HUB-005, docs/13 §5.4): the lane
 * selection, the preset of a new session and the session commands for the
 * selected lanes. Each command goes to `POST /api/v1/hub/range/command`;
 * the hub view shows the refusal of each lane on its tile.
 */
export default function RangeBar({
  selected,
  total,
  onSelectAll,
  onClear,
  onResult,
}: {
  selected: string[];
  total: number;
  onSelectAll: () => void;
  onClear: () => void;
  onResult: (result: RangeResult) => void;
}) {
  const [presets, setPresets] = useState<PresetSummary[]>([]);
  const [presetId, setPresetId] = useState('');
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<RangeResult | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    requestJson<PresetSummary[]>('/api/v1/presets')
      .then((list) => {
        if (!active) return;
        // Only the built-in presets are on each station.
        const builtIn = list.filter((preset) => preset.source === 'builtin');
        setPresets(builtIn);
        setPresetId(
          (current) =>
            current || (builtIn.find((preset) => preset.start === 'manual') ?? builtIn[0])?.id || '',
        );
      })
      .catch((reason: unknown) => {
        if (active) setError(errorMessage(reason));
      });
    return () => {
      active = false;
    };
  }, []);

  const send = (name: RangeCommandName) => {
    const preset = presets.find((item) => item.id === presetId) ?? null;
    setBusy(true);
    setError(null);
    requestJson<unknown>('/api/v1/hub/range/command', {
      method: 'POST',
      body: JSON.stringify(rangeBody(name, selected, preset)),
    })
      .then((answer) => {
        const parsed = parseRangeAnswer(answer);
        if (!parsed) throw new Error(t('hub.range.badAnswer'));
        setResult(parsed);
        onResult(parsed);
      })
      .catch((reason: unknown) => setError(errorMessage(reason)))
      .finally(() => setBusy(false));
  };

  const commandLabel = (name: string) => t(`hub.range.cmd.${name}` as MessageKey);
  return (
    <section className="hub-range" aria-label={t('hub.range.label')}>
      <div className="hub-range-row">
        <span className="hub-range-count">{t('hub.range.selected', { count: selected.length, total })}</span>
        <button type="button" onClick={onSelectAll} disabled={total === 0}>
          {t('hub.range.selectAll')}
        </button>
        <button type="button" onClick={onClear} disabled={selected.length === 0}>
          {t('hub.range.clear')}
        </button>
        <label className="hub-range-preset">
          {t('hub.range.preset')}
          <select value={presetId} onChange={(event) => setPresetId(event.target.value)}>
            {presets.map((preset) => (
              <option key={preset.id} value={preset.id}>
                {preset.name}
              </option>
            ))}
          </select>
        </label>
      </div>
      <div className="hub-range-row">
        {RANGE_COMMANDS.map((name) => (
          <button
            key={name}
            type="button"
            disabled={busy || selected.length === 0 || (name === 'session.new' && !presetId)}
            onClick={() => send(name)}
          >
            {commandLabel(name)}
          </button>
        ))}
      </div>
      {result && (
        <p className="hub-range-result" role="status">
          {result.spreadMs !== null
            ? t('hub.range.appliedWithin', {
                command: commandLabel(result.name),
                applied: result.applied,
                count: result.lanes.length,
                ms: Math.round(result.spreadMs),
              })
            : t('hub.range.applied', {
                command: commandLabel(result.name),
                applied: result.applied,
                count: result.lanes.length,
              })}
        </p>
      )}
      {error && (
        <p className="hub-error" role="alert">
          {error}
        </p>
      )}
    </section>
  );
}
