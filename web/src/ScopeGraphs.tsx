import { useMemo } from 'react';
import { probability_json, scope_curves_json, session_statistics_json } from '../pkg/oosst_wasm';
import { requestJson } from './api';
import { Plot } from './AnalysisCharts';
import type { MetricRows } from './chartData';
import { statisticsShotsJson } from './GroupStatistics';
import { statisticsShots } from './shotNumbers';
import { shotsOnFace } from './sessionFace';
import { t, tCount } from './i18n';
import SessionOptions from './SessionOptions';
import type { SessionChoice } from './sessionOption';
import { tabListKeyDown } from './keyboard';
import { useScoreMode } from './scoreMode';
import { ascending, coordinationRange, intervalBars, scopeTraceInput } from './scopeGraphData';
import { useAppSetting } from './appSettings';
import type { TraceAnswer } from './traceOverlay';
import type { Shot, Snapshot, Target } from './types';
import { useLoad } from './useLoad';
import { useChartChoice } from './chartChoices';

type Tab = 'distance' | 'coordination' | 'shift' | 'speed' | 'intervals' | 'probability';
const TABS: Tab[] = ['distance', 'coordination', 'shift', 'speed', 'intervals', 'probability'];
/** The scope graph window around the shot (docs/11 §5). */
const BEFORE_MS = 2000;
const AFTER_MS = 500;
/** At most this many shots in one traces request (docs/17). */
const MAX_SHOTS = 200;

interface Curves {
  offsets_ms: number[];
  r_mm: (number | null)[];
  x_mm: (number | null)[];
  y_mm: (number | null)[];
  speed_mm_s: (number | null)[];
  n: number[];
}
interface Shift {
  offsets_ms: number[];
  mean_tenths: (number | null)[];
}

function parse<T>(text: string): T | null {
  const answer = JSON.parse(text) as { ok: true; result: T } | { ok: false };
  return answer.ok ? answer.result : null;
}

const tracesPath = (session: string, shots: readonly number[]) =>
  `${session}/traces?shots=${shots.join(',')}&before_ms=${BEFORE_MS}&after_ms=${AFTER_MS}`;

interface Model {
  title: string;
  curves: Curves;
  shift: Shift;
}

/** The scope curves of another saved session; `null` for a session without result shots. */
async function readModel(path: string, signal: AbortSignal): Promise<Model | null> {
  const detail = await requestJson<{
    snapshot: { title: string; shots: Shot[]; faces?: Snapshot['faces'] };
    target: Target;
  }>(path, { signal });
  const { shots, faces } = detail.snapshot;
  // The curves have one target, so a session with a target swap gives its first face.
  const valid = shotsOnFace(statisticsShots(shots), faces, detail.target.id).slice(0, MAX_SHOTS);
  if (!valid.length) return null;
  const numbers = valid.map((shot) => shot.number);
  const { traces } = await requestJson<{ traces: TraceAnswer[] }>(tracesPath(path, numbers), { signal });
  const result = parse<{ curves: Curves; shift: Shift }>(
    scope_curves_json(
      JSON.stringify(scopeTraceInput(Array.isArray(traces) ? traces : [])),
      JSON.stringify(detail.target),
    ),
  );
  return result && { title: detail.snapshot.title, ...result };
}

/**
 * scope graphs for the shots of the statistics scope (FR-PAR-005,
 * docs/11 §5): scope-mean curves, intervals and probability from the core.
 */
export default function ScopeGraphs({
  sessionId,
  sessions,
  shots,
  rows,
  target,
  oneFace,
  revision,
  modelId,
  onModelId,
}: {
  sessionId: string;
  /** The other saved sessions: each one can be the model. */
  sessions: SessionChoice[];
  /** The shots of the statistics scope on the face `target`. */
  shots: Shot[];
  rows: MetricRows;
  target: Target;
  /** The session has a target swap: the graphs name their face. */
  oneFace: boolean;
  /** A new value reads the traces again. */
  revision: number;
  /** The model session (FR-PAR-006); History holds it for the compare panel. */
  modelId: string;
  onModelId: (id: string) => void;
}) {
  const [tab, setTab] = useChartChoice<Tab>('scope_graph', TABS, 'distance');
  const [scoreMode] = useScoreMode();
  // Compare with model (FR-PAR-006): another saved session.
  const { data: model, error: modelError } = useLoad<Model | null>(
    modelId ? `/api/v1/history/sessions/${encodeURIComponent(modelId)}` : null,
    { read: readModel, revision },
  );
  const numbers = shots.slice(0, MAX_SHOTS).map((shot) => shot.number);
  const { data: scopeTraces, error: tracesError } = useLoad<{ traces: TraceAnswer[] }>(
    numbers.length ? tracesPath(`/api/v1/history/sessions/${encodeURIComponent(sessionId)}`, numbers) : null,
    { subject: sessionId, revision },
  );
  const answers = scopeTraces?.traces;
  const targetJson = JSON.stringify(target);
  const scope = useMemo(
    () =>
      Array.isArray(answers) && answers.length
        ? parse<{ curves: Curves; shift: Shift }>(
            scope_curves_json(JSON.stringify(scopeTraceInput(answers)), targetJson),
          )
        : null,
    [answers, targetJson],
  );
  const coordination = useMemo(() => {
    const stats = JSON.parse(session_statistics_json(statisticsShotsJson(shots), JSON.stringify(rows))) as {
      metrics: { key: string; mean: number; sd: number | null }[];
    };
    return stats.metrics.find((metric) => metric.key === 'coord_slope_mm_s') ?? null;
  }, [shots, rows]);
  const sigma = useAppSetting<number>('analysis.probability.sigma_ammo_mm');
  const samples = useAppSetting<number>('analysis.probability.samples');
  const chance = useMemo(
    () =>
      tab === 'probability'
        ? parse<{ expected_total: number; shares: { score: number; share_pct: number }[] }>(
            probability_json(
              JSON.stringify(shots.map((shot) => [shot.x_mm, shot.y_mm])),
              targetJson,
              sigma,
              samples,
              1,
            ),
          )
        : null,
    [tab, shots, targetJson, sigma, samples],
  );
  const curves = scope?.curves;
  // The model has the same grid as the scope (docs/11 §5).
  const modelSeries = (values: (m: NonNullable<typeof model>) => (number | null)[]) =>
    model
      ? [
          {
            label: t('scopeGraphs.modelSeries', { title: model.title }),
            values: values(model),
            color: 'var(--series-model)',
            line: true,
            dash: [6, 4],
          },
        ]
      : [];
  const seconds = (curves?.offsets_ms ?? []).map((offset) => offset / 1000);
  let caption = '';
  const time = t('scopeGraphs.timeAxis');
  const score = t('stats.score');
  let plot: Omit<Parameters<typeof Plot>[0], 'label'> = {
    x: [],
    xTitle: '',
    yTitle: '',
    series: [],
    bars: false,
  };
  if (tab === 'distance' && curves) {
    plot = {
      x: seconds,
      xTitle: time,
      yTitle: t('scopeGraphs.distanceAxis'),
      series: [
        { label: t('scopeGraphs.r'), values: curves.r_mm, color: 'var(--series-teal)', line: true },
        { label: t('analysis.x'), values: curves.x_mm, color: 'var(--series-blue)', line: true },
        { label: t('analysis.y'), values: curves.y_mm, color: 'var(--series-amber)', line: true },
        ...modelSeries((m) => m.curves.r_mm),
      ],
      bars: false,
    };
    const n = Math.max(0, ...curves.n);
    caption = tCount('scopeGraphs.shots', n, { n });
  } else if (tab === 'coordination' && curves) {
    const range = coordinationRange(curves.offsets_ms);
    plot = {
      x: seconds,
      xTitle: time,
      yTitle: t('scopeGraphs.distanceAxis'),
      series: [
        { label: t('scopeGraphs.r'), values: curves.r_mm, color: 'var(--series-teal)', line: true },
        {
          label: t('scopeGraphs.release'),
          values: curves.r_mm.map((value, index) =>
            range && index >= range[0] && index <= range[1] ? value : null,
          ),
          color: 'var(--series-violet)',
          line: true,
        },
        ...modelSeries((m) => m.curves.r_mm),
      ],
      bars: false,
    };
    caption = coordination
      ? t('scopeGraphs.coordination', {
          mean: coordination.mean.toFixed(1),
          sd: coordination.sd == null ? '--' : coordination.sd.toFixed(1),
        })
      : t('charts.noValues');
  } else if (tab === 'shift' && scope) {
    plot = {
      x: scope.shift.offsets_ms,
      xTitle: t('scopeGraphs.shiftAxis'),
      yTitle: t('scopeGraphs.meanScore'),
      series: [
        {
          label: t('scopeGraphs.meanScore'),
          values: scope.shift.mean_tenths.map((value) => (value == null ? null : value / 10)),
          color: 'var(--series-violet)',
          line: true,
        },
        ...modelSeries((m) => m.shift.mean_tenths.map((value) => (value == null ? null : value / 10))),
      ],
      bars: false,
    };
  } else if (tab === 'speed' && curves) {
    plot = {
      x: seconds,
      xTitle: time,
      yTitle: t('scopeGraphs.speedAxis'),
      series: [
        { label: t('analysis.speed'), values: curves.speed_mm_s, color: 'var(--series-blue)', line: true },
        ...modelSeries((m) => m.curves.speed_mm_s),
      ],
      bars: false,
    };
  } else if (tab === 'intervals') {
    const bars = intervalBars(shots, scoreMode);
    plot = {
      x: bars.map((bar) => bar.x),
      xTitle: t('analysis.sessionTimeS'),
      yTitle: score,
      series: [
        {
          label: t('scopeGraphs.ten'),
          values: bars.map((bar) => (bar.ten ? bar.score : null)),
          color: 'var(--series-amber)',
        },
        {
          label: t('stats.score'),
          values: bars.map((bar) => (bar.ten ? null : bar.score)),
          color: 'var(--series-blue)',
        },
      ],
      bars: true,
      scoreBars: true,
    };
  } else if (tab === 'probability' && chance) {
    const shares = ascending(chance.shares);
    plot = {
      x: shares.map((share) => share.score),
      xTitle: score,
      yTitle: t('scopeGraphs.share'),
      series: [
        {
          label: t('scopeGraphs.share'),
          values: shares.map((share) => share.share_pct),
          color: 'var(--series-green)',
        },
      ],
      bars: true,
      xStep: 1,
    };
    caption = t('scopeGraphs.expectedTotal', { total: chance.expected_total.toFixed(1) });
  }
  return (
    <section
      className="scope-graphs"
      aria-label={t('scopeGraphs.title')}
      data-tab={tab}
      data-points={plot.x.length}
      data-model={model ? 'loaded' : ''}
      data-series={plot.series.length}
    >
      <header className="analysis-charts-controls">
        <h3>{t('scopeGraphs.title')}</h3>
        <label>
          {t('scopeGraphs.model')}
          <select value={modelId} onChange={(event) => onModelId(event.target.value)}>
            <option value="">{t('scopeGraphs.noModel')}</option>
            <SessionOptions sessions={sessions} />
          </select>
        </label>
        <div role="tablist" aria-label={t('scopeGraphs.title')} onKeyDown={tabListKeyDown}>
          {TABS.map((item) => (
            <button
              key={item}
              role="tab"
              aria-selected={tab === item}
              className={`button ${tab === item ? 'button-primary' : 'button-secondary'}`}
              onClick={() => setTab(item)}
            >
              {t(`scopeGraphs.tab.${item}`)}
            </button>
          ))}
        </div>
      </header>
      {(tracesError ?? modelError) && (
        <p className="form-error" role="alert">
          {t('compare.failed', { message: tracesError ?? modelError ?? '' })}
        </p>
      )}
      {oneFace && (
        <p className="analysis-charts-caption">{t('scopeGraphs.oneFace', { target: target.name })}</p>
      )}
      {shots.length > MAX_SHOTS && tab !== 'intervals' && tab !== 'probability' && (
        <p className="analysis-charts-caption">
          {t('scopeGraphs.limited', { max: MAX_SHOTS, total: shots.length })}
        </p>
      )}
      {caption && <p className="analysis-charts-caption">{caption}</p>}
      <Plot label={t(`scopeGraphs.tab.${tab}`)} {...plot} />
    </section>
  );
}
