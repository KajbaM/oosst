import { useMemo } from 'react';
import { personal_bests_json, progress_json, training_volume_json } from '../pkg/oosst_wasm';
import { DatePlot, dateLabels } from './AnalysisCharts';
import { metricDefinitions, metricTitle } from './analysisPreferences';
import { localDay } from './historyScope';
import { t } from './i18n';
import {
  groupTimes,
  hasNoResult,
  monthColumns,
  isSimulated,
  localEntries,
  progressPoints,
  type ProgressEntry,
  type ProgressGroup,
} from './progressData';
import { formatTenths, useScoreMode } from './scoreMode';
import { useLoad } from './useLoad';
import { useChartChoice, useChartValue } from './chartChoices';
import { boolCodec, useViewSetting } from './viewSettings';

/** The training calendar covers this many weeks (FR-HIST-004). */
const WEEKS = 26;

interface Best {
  tenths: number;
  session_id: string;
  date: string;
}
interface Bests {
  discipline_id: string | null;
  preset_id: string | null;
  preset_name: string | null;
  best_total: Best | null;
  best_series: Best | null;
  best_average_10: Best | null;
}
interface Volume {
  from: string;
  to: string;
  days: { date: string; shots: number }[];
  dry_pct: number;
  live_pct: number;
}

function parse<T>(text: string): T | null {
  const answer = JSON.parse(text) as { ok: true; result: T } | { ok: false };
  return answer.ok ? answer.result : null;
}

const today = () => localDay(new Date().toISOString());

/** A `YYYY-MM-DD` day in the date format of the browser. */
function dayLabel(date: string): string {
  const [year, month, day] = date.split('-').map(Number);
  const time = new Date(year, month - 1, day).getTime();
  return Number.isFinite(time) ? dateLabels([time])[0] : date;
}

/** Each day from `from` to `to` (UTC), `YYYY-MM-DD`. */
function daysBetween(from: string, to: string): string[] {
  const out: string[] = [];
  for (
    let day = new Date(`${from}T00:00:00Z`);
    day <= new Date(`${to}T00:00:00Z`);
    day.setUTCDate(day.getUTCDate() + 1)
  )
    out.push(day.toISOString().slice(0, 10));
  return out;
}

const GROUPINGS = ['session', 'week', 'month'] as const;

/**
 * History progress for the sessions of the History filters (FR-HIST-002…004,
 * docs/11 §6): progress chart, personal bests and training calendar. The
 * core computes the groups, the bests and the volume (A2).
 */
export default function ProgressPanel({
  allowed,
  disciplineNames,
  revision,
}: {
  allowed: ReadonlySet<string>;
  disciplineNames: ReadonlyMap<string, string>;
  /** A new value reads the sessions again. */
  revision: string;
}) {
  // An empty view looks like a library without sessions, so an error shows (A10).
  const { data, error } = useLoad<ProgressEntry[]>('/api/v1/history/progress', { revision });
  const all = useMemo(() => (Array.isArray(data) ? localEntries(data) : []), [data]);
  // A simulated session is no training, so it counts only on request (FR-HIST-006).
  const [withSimulator, setWithSimulator] = useViewSetting('history', 'progress_simulator', boolCodec, false);
  const entries = useMemo(
    () => (withSimulator ? all : all.filter((entry) => !isSimulated(entry))),
    [all, withSimulator],
  );
  const [value, setValue] = useChartValue('progress_value', ['average', 'total', 'mean_radius'], 'average');
  const [scoreMode] = useScoreMode();
  const [grouping, setGrouping] = useChartChoice('progress_grouping', GROUPINGS, 'session');
  // The view gives a new set on each render; the groups change only with its ids.
  const allowedKey = [...allowed].sort().join('\n');
  const ids = useMemo(() => new Set(allowedKey.split('\n')), [allowedKey]);
  const simulated = useMemo(
    () => all.filter((entry) => isSimulated(entry) && ids.has(entry.id)).length,
    [all, ids],
  );
  const filtered = useMemo(() => entries.filter((entry) => ids.has(entry.id)), [entries, ids]);
  const sightersOnly = filtered.filter(hasNoResult).length;
  const groups = useMemo(
    () =>
      parse<ProgressGroup[]>(
        progress_json(JSON.stringify(progressPoints(entries, ids, value, scoreMode)), grouping, value),
      ) ?? [],
    [entries, ids, value, grouping, scoreMode],
  );
  const times = useMemo(() => groupTimes(groups), [groups]);
  const means = useMemo(() => groups.map((group) => group.mean), [groups]);
  const bests = useMemo(
    () =>
      (parse<Bests[]>(personal_bests_json(JSON.stringify(filtered), scoreMode)) ?? []).filter(
        (item) => item.best_total ?? item.best_series ?? item.best_average_10,
      ),
    [filtered, scoreMode],
  );
  const volume = useMemo(
    () => parse<Volume>(training_volume_json(JSON.stringify(filtered), today(), WEEKS)),
    [filtered],
  );
  const days = useMemo(
    () => (volume ? daysBetween(volume.from, volume.to).map((day) => ({ day, text: dayLabel(day) })) : []),
    [volume],
  );
  const byDay = new Map((volume?.days ?? []).map((day) => [day.date, day.shots]));
  const maxShots = Math.max(1, ...byDay.values());
  const definitions = metricDefinitions();
  const valueLabel =
    {
      average: t('progress.average'),
      total: t('progress.total'),
      mean_radius: t('progress.meanRadius'),
    }[value] ??
    metricTitle(value) ??
    value;
  const titleOf = (id: string) => entries.find((entry) => entry.id === id)?.title ?? id;
  const best = (item: Best | null, decimals = false) =>
    item ? (
      <>
        {decimals ? (item.tenths / 10).toFixed(2) : formatTenths(item.tenths, scoreMode)}{' '}
        <small>
          {dayLabel(item.date)} · {titleOf(item.session_id)}
        </small>
      </>
    ) : (
      '--'
    );
  if (error !== null)
    return (
      <section className="progress-panel" aria-label={t('progress.title')}>
        <div className="settings-warning" role="alert">
          {t('progress.loadFailed', { message: error })}
        </div>
      </section>
    );
  return (
    <section className="progress-panel" aria-label={t('progress.title')} data-points={groups.length}>
      <div className="progress-chart">
        <div className="analysis-charts-controls">
          <label>
            {t('progress.value')}
            <select value={value} onChange={(event) => setValue(event.target.value)}>
              <option value="average">{t('progress.average')}</option>
              <option value="total">{t('progress.total')}</option>
              <option value="mean_radius">{t('progress.meanRadius')}</option>
              {definitions.map((definition) => (
                <option key={definition.key} value={definition.key}>
                  {definition.label}
                </option>
              ))}
            </select>
          </label>
          <label>
            {t('progress.grouping')}
            <select value={grouping} onChange={(event) => setGrouping(event.target.value as typeof grouping)}>
              <option value="session">{t('progress.bySession')}</option>
              <option value="week">{t('progress.byWeek')}</option>
              <option value="month">{t('progress.byMonth')}</option>
            </select>
          </label>
          {simulated > 0 && (
            <label>
              <input
                type="checkbox"
                checked={withSimulator}
                onChange={(event) => setWithSimulator(event.target.checked)}
              />
              {t(simulated === 1 ? 'progress.simulatorOne' : 'progress.simulator', { sessions: simulated })}
            </label>
          )}
        </div>
        <DatePlot
          label={t('progress.title')}
          valueLabel={valueLabel}
          times={times}
          values={means}
          withTime={grouping === 'session'}
        />
        {sightersOnly > 0 && (
          <p className="analysis-charts-caption">
            {t(sightersOnly === 1 ? 'progress.sightersOnlyOne' : 'progress.sightersOnly', {
              sessions: sightersOnly,
            })}
          </p>
        )}
      </div>
      <div className="progress-bests">
        <h3>{t('progress.bests')}</h3>
        <div className="table-scroll">
          <table className="stats-table" aria-label={t('progress.bests')}>
            <thead>
              <tr>
                <th>{t('progress.discipline')}</th>
                <th>{t('progress.preset')}</th>
                <th>{t('progress.bestTotal')}</th>
                <th>{t('progress.bestSeries')}</th>
                <th>{t('progress.bestAverage')}</th>
              </tr>
            </thead>
            <tbody>
              {bests.map((item) => (
                <tr key={`${item.discipline_id}|${item.preset_id}`}>
                  <td>
                    {item.discipline_id
                      ? (disciplineNames.get(item.discipline_id) ?? item.discipline_id)
                      : '--'}
                  </td>
                  <td>{item.preset_name ?? item.preset_id ?? '--'}</td>
                  <td>{best(item.best_total)}</td>
                  <td>{best(item.best_series)}</td>
                  <td>{best(item.best_average_10, true)}</td>
                </tr>
              ))}
              {bests.length === 0 && (
                <tr>
                  <td colSpan={5}>{t('progress.noBests')}</td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
      </div>
      {volume && (
        <figure className="training-calendar" aria-label={t('progress.calendar')}>
          <figcaption>
            {t('progress.calendarCaption', {
              dry: volume.dry_pct.toFixed(1),
              live: volume.live_pct.toFixed(1),
            })}
          </figcaption>
          <div className="training-calendar-months" aria-hidden="true">
            {monthColumns(days.map(({ day }) => day)).map(({ month, column }) => (
              <span key={column} style={{ gridColumnStart: column }}>
                {month}
              </span>
            ))}
          </div>
          <div className="training-calendar-grid">
            {days.map(({ day, text }) => {
              const shots = byDay.get(day) ?? 0;
              return (
                <span
                  key={day}
                  className="training-day"
                  data-date={day}
                  data-shots={shots}
                  title={t(shots === 1 ? 'progress.dayShotsOne' : 'progress.dayShots', { date: text, shots })}
                  style={{ opacity: shots ? 0.25 + (0.75 * shots) / maxShots : 0.08 }}
                />
              );
            })}
          </div>
        </figure>
      )}
    </section>
  );
}
