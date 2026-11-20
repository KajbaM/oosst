import { useEffect, useMemo, useState } from 'react';
import { personal_bests_json, progress_json, training_volume_json } from '../pkg/oosst_wasm';
import { requestJson } from './api';
import { Plot } from './AnalysisCharts';
import { metricDefinitions } from './analysisPreferences';
import { t } from './i18n';
import { progressPoints, type ProgressEntry } from './progressData';
import { formatScore } from './score';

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

const today = () => new Date().toISOString().slice(0, 10);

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

/**
 * History progress for the sessions of the History filters (FR-HIST-002…004,
 * docs/11 §6): progress chart, personal bests and training calendar. The
 * core computes the groups, the bests and the volume (A2).
 */
export default function ProgressPanel({
  allowed,
  disciplineNames,
}: {
  allowed: ReadonlySet<string>;
  disciplineNames: ReadonlyMap<string, string>;
}) {
  const [entries, setEntries] = useState<ProgressEntry[]>([]);
  const [value, setValue] = useState('average');
  const [grouping, setGrouping] = useState<'session' | 'week' | 'month'>('session');
  useEffect(() => {
    let active = true;
    void requestJson<ProgressEntry[]>('/api/v1/history/progress')
      .then((answer) => {
        if (active) setEntries(Array.isArray(answer) ? answer : []);
      })
      .catch(() => {
        if (active) setEntries([]);
      });
    return () => {
      active = false;
    };
  }, []);
  const filtered = useMemo(() => entries.filter((entry) => allowed.has(entry.id)), [entries, allowed]);
  const groups =
    parse<{ start: string; n: number; mean: number }[]>(
      progress_json(JSON.stringify(progressPoints(entries, allowed, value)), grouping),
    ) ?? [];
  const bests = parse<Bests[]>(personal_bests_json(JSON.stringify(filtered))) ?? [];
  const volume = parse<Volume>(training_volume_json(JSON.stringify(filtered), today(), WEEKS));
  const byDay = new Map((volume?.days ?? []).map((day) => [day.date, day.shots]));
  const maxShots = Math.max(1, ...byDay.values());
  const definitions = metricDefinitions();
  const titleOf = (id: string) => entries.find((entry) => entry.id === id)?.title ?? id;
  const best = (item: Best | null, decimals = false) =>
    item ? (
      <>
        {decimals ? (item.tenths / 10).toFixed(2) : formatScore(Math.round(item.tenths))}{' '}
        <small>
          {item.date} · {titleOf(item.session_id)}
        </small>
      </>
    ) : (
      '--'
    );
  return (
    <section className="progress-panel" aria-label={t('progress.title')} data-points={groups.length}>
      <h3>{t('progress.title')}</h3>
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
      </div>
      <Plot
        label={t('progress.title')}
        x={groups.map((group) => Date.parse(`${group.start}T00:00:00Z`) / 86_400_000)}
        series={[
          {
            label: t('progress.mean'),
            values: groups.map((group) => group.mean),
            color: '#8bcbb3',
            line: true,
          },
        ]}
        bars={false}
      />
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
          </tbody>
        </table>
      </div>
      {volume && (
        <figure className="training-calendar" aria-label={t('progress.calendar')}>
          <figcaption>
            {t('progress.calendarCaption', {
              dry: volume.dry_pct.toFixed(1),
              live: volume.live_pct.toFixed(1),
            })}
          </figcaption>
          <div className="training-calendar-grid">
            {daysBetween(volume.from, volume.to).map((day) => {
              const shots = byDay.get(day) ?? 0;
              return (
                <span
                  key={day}
                  className="training-day"
                  data-date={day}
                  data-shots={shots}
                  title={t('progress.dayShots', { date: day, shots })}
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
