import { useMemo, useRef, useState } from 'react';
import { errorMessage, requestJson } from '../api';
import { t, type MessageKey } from '../i18n';
import type { PresetSummary, Shooter } from '../types';
import { useLoad } from '../useLoad';
import LaneShooters from './LaneShooters';
import {
  parseRangeAnswer,
  RANGE_COMMANDS,
  rangeBody,
  shooterNames,
  type RangeCommandName,
  type RangeLane,
  type RangeResult,
  type TypedName,
} from './rangeModel';
import { byName } from '../nameOrder';

/** The longest time that a command without an answer of each lane locks the buttons. */
const LOCK_MS = 1_000;

/**
 * The range bar of the hub view (FR-HUB-005, docs/13 §5.4): the lane
 * selection, the preset and the shooters (FR-HUB-008) of a new session and
 * the session commands for the selected lanes. Each command goes to `POST /api/v1/hub/range/command`;
 * the hub view shows the problem of each lane on its tile.
 */
export default function RangeBar({
  selected,
  total,
  onSelectAll,
  onClear,
  onResult,
}: {
  selected: RangeLane[];
  total: number;
  onSelectAll: () => void;
  onClear: () => void;
  onResult: (result: RangeResult) => void;
}) {
  const list = useLoad<PresetSummary[]>('/api/v1/presets');
  // Only the built-in presets are on each station.
  const presets = useMemo(
    () => (list.data ?? []).filter((preset) => preset.source === 'builtin'),
    [list.data],
  );
  const shooters = useLoad<{ shooters: Shooter[] }>('/api/v1/shooters');
  const known = useMemo(
    () => [...new Set(byName(shooters.data?.shooters ?? []).map((shooter) => shooter.name))],
    [shooters.data],
  );
  const [typed, setTyped] = useState<ReadonlyMap<string, TypedName>>(new Map());
  const names = shooterNames(selected, typed);
  const [chosen, setChosen] = useState('');
  const presetId = chosen || (presets.find((preset) => preset.start === 'manual') ?? presets[0])?.id || '';
  // The setup of a new session needs much space, so it is open only while
  // the selected lanes can get one (FR-HUB-020). A click of the user is in
  // force until that changes.
  const ready = selected.length > 0 && !selected.some((lane) => lane.inProgress);
  const [choice, setChoice] = useState<{ ready: boolean; open: boolean } | null>(null);
  const open = choice?.ready === ready ? choice.open : ready;
  // A silent lane answers with a time-out after some seconds. The other
  // lanes must take the next command before that (FR-HUB-021).
  const [busy, setBusy] = useState<{ name: RangeCommandName; slow: boolean } | null>(null);
  const locked = busy !== null && !busy.slow;
  const newest = useRef(0);
  // An ended session cannot continue, so End asks first.
  const [ending, setEnding] = useState(false);
  // Without a lane, the question ends: a later selection is not its answer.
  if (ending && selected.length === 0) setEnding(false);
  const [result, setResult] = useState<RangeResult | null>(null);
  const [error, setError] = useState<string | null>(null);

  const send = (name: RangeCommandName) => {
    const preset = presets.find((item) => item.id === presetId) ?? null;
    const number = ++newest.current;
    const isNewest = () => number === newest.current;
    setBusy({ name, slow: false });
    const lock = window.setTimeout(() => isNewest() && setBusy({ name, slow: true }), LOCK_MS);
    setEnding(false);
    setError(null);
    requestJson<unknown>('/api/v1/hub/range/command', {
      method: 'POST',
      body: JSON.stringify(
        rangeBody(
          name,
          selected.map((lane) => lane.stationId),
          preset,
          names,
        ),
      ),
    })
      .then((answer) => {
        const parsed = parseRangeAnswer(answer);
        if (!parsed) throw new Error(t('hub.range.badAnswer'));
        // The hub can have new shooters now.
        if (name === 'session.new') shooters.reload();
        // The newer command tells which lane still owes an answer.
        if (!isNewest()) return;
        setResult(parsed);
        onResult(parsed);
      })
      .catch((reason: unknown) => isNewest() && setError(errorMessage(reason)))
      .finally(() => {
        window.clearTimeout(lock);
        if (isNewest()) setBusy(null);
      });
  };

  const commandLabel = (name: string) => t(`hub.range.cmd.${name}` as MessageKey);
  const commandButton = (name: RangeCommandName) => (
    <button
      key={name}
      type="button"
      className={`button button-${name === 'session.end' ? 'danger' : 'secondary'}`}
      disabled={locked || selected.length === 0 || (name === 'session.new' && !presetId)}
      onClick={() => (name === 'session.end' ? setEnding(true) : send(name))}
    >
      {commandLabel(name)}
    </button>
  );
  return (
    <section className="hub-range" aria-label={t('hub.range.label')}>
      <div className="hub-range-row">
        <span className="hub-range-count">{t('hub.range.selected', { count: selected.length, total })}</span>
        <button
          type="button"
          className="button button-secondary"
          onClick={onSelectAll}
          disabled={total === 0}
        >
          {t('hub.range.selectAll')}
        </button>
        <button
          type="button"
          className="button button-secondary"
          onClick={onClear}
          disabled={selected.length === 0}
        >
          {t('hub.range.clear')}
        </button>
      </div>
      <details
        className="hub-range-setup"
        open={open}
        onToggle={(event) => {
          // The event also comes after a change of `open` by this component.
          if (event.currentTarget.open !== open) setChoice({ ready, open: event.currentTarget.open });
        }}
      >
        <summary>{t('hub.range.setup')}</summary>
        <div className="hub-range-row">
          <label className="hub-range-field">
            {t('hub.range.preset')}
            <select value={presetId} onChange={(event) => setChosen(event.target.value)}>
              {presets.map((preset) => (
                <option key={preset.id} value={preset.id}>
                  {preset.name}
                </option>
              ))}
            </select>
          </label>
        </div>
        <LaneShooters
          lanes={selected}
          names={names}
          known={known}
          onName={(lane, name) =>
            setTyped((current) => new Map(current).set(lane.stationId, { sessionId: lane.sessionId, name }))
          }
        />
        <div className="hub-range-row">{commandButton('session.new')}</div>
      </details>
      <div className="hub-range-row">
        {RANGE_COMMANDS.filter((name) => name !== 'session.new').map(commandButton)}
      </div>
      {ending && (
        <div className="hub-range-row" role="group" aria-label={t('hub.range.endQuestion')}>
          <span>{t('hub.range.endHelp')}</span>
          <button
            type="button"
            className="button button-danger"
            disabled={locked}
            onClick={() => send('session.end')}
          >
            {t('hub.range.endConfirm', { count: selected.length })}
          </button>
          <button type="button" className="button button-secondary" onClick={() => setEnding(false)}>
            {t('hub.range.endCancel')}
          </button>
        </div>
      )}
      {busy?.slow && (
        <p className="hub-range-result" role="status">
          {t('hub.range.waiting', { command: commandLabel(busy.name) })}
        </p>
      )}
      {result && !busy?.slow && (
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
      {(error ?? list.error) && (
        <p className="hub-error" role="alert">
          {error ?? list.error}
        </p>
      )}
    </section>
  );
}
