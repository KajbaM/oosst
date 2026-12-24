import { useEffect, useMemo, useState } from 'react';
import { probability_json, scope_curves_json, session_statistics_json } from '../pkg/oosst_wasm';
import { requestJson } from './api';
import { Plot } from './AnalysisCharts';
import type { MetricRows } from './chartData';
import { statisticsShotsJson } from './GroupStatistics';
import { statisticsShots } from './shotNumbers';
import { t } from './i18n';
import { tabListKeyDown } from './keyboard';
import { coordinationRange, intervalBars, scopeTraceInput } from './scopeGraphData';
import { useAppSetting } from './appSettings';
import type { TraceAnswer } from './traceOverlay';
import type { Shot, Target } from './types';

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

/**
 * scope graphs for the shots of the statistics scope (FR-PAR-005,
 * docs/11 §5): scope-mean curves, intervals and probability from the core.
 */
export default function ScopeGraphs({
  sessionId,
  shots,
  rows,
  target,
  modelId,
  onModelId,
}: {
  sessionId: string;
  shots: Shot[];
  rows: MetricRows;
  target: Target;
  /** The model session (FR-PAR-006); History holds it for the compare panel. */
  modelId: string;
  onModelId: (id: string) => void;
}) {
  const [tab, setTab] = useState<Tab>('distance');
  const [answers, setAnswers] = useState<TraceAnswer[]>([]);
  // Compare with model (FR-PAR-006): another saved session.
  const [sessions, setSessions] = useState<{ id: string; title: string }[]>([]);
  const [model, setModel] = useState<{ title: string; curves: Curves; shift: Shift } | null>(null);
  useEffect(() => {
    let active = true;
    void requestJson<{ id: string; title: string }[]>('/api/v1/history/sessions')
      .then((list) => {
        if (active) setSessions(Array.isArray(list) ? list.filter((item) => item.id !== sessionId) : []);
      })
      .catch(() => {
        if (active) setSessions([]);
      });
    return () => {
      active = false;
    };
  }, [sessionId]);
  useEffect(() => {
    setModel(null);
    if (!modelId) return;
    let active = true;
    void (async () => {
      const detail = await requestJson<{ snapshot: { title: string; shots: Shot[] }; target: Target }>(
        `/api/v1/history/sessions/${encodeURIComponent(modelId)}`,
      );
      const valid = statisticsShots(detail.snapshot.shots).slice(0, MAX_SHOTS);
      if (!valid.length) return;
      const traces = await requestJson<{ traces: TraceAnswer[] }>(
        `/api/v1/history/sessions/${encodeURIComponent(modelId)}/traces?shots=${valid.map((shot) => shot.number).join(',')}&before_ms=${BEFORE_MS}&after_ms=${AFTER_MS}`,
      );
      const result = parse<{ curves: Curves; shift: Shift }>(
        scope_curves_json(
          JSON.stringify(scopeTraceInput(Array.isArray(traces.traces) ? traces.traces : [])),
          JSON.stringify(detail.target),
        ),
      );
      if (active && result) setModel({ title: detail.snapshot.title, ...result });
    })().catch(() => {
      if (active) setModel(null);
    });
    return () => {
      active = false;
    };
  }, [modelId]);
  const numbers = shots
    .slice(0, MAX_SHOTS)
    .map((shot) => shot.number)
    .join(',');
  useEffect(() => {
    if (!numbers) {
      setAnswers([]);
      return;
    }
    let active = true;
    void requestJson<{ traces: TraceAnswer[] }>(
      `/api/v1/history/sessions/${encodeURIComponent(sessionId)}/traces?shots=${numbers}&before_ms=${BEFORE_MS}&after_ms=${AFTER_MS}`,
    )
      .then((answer) => {
        if (active) setAnswers(Array.isArray(answer.traces) ? answer.traces : []);
      })
      .catch(() => {
        if (active) setAnswers([]);
      });
    return () => {
      active = false;
    };
  }, [sessionId, numbers]);
  const targetJson = JSON.stringify(target);
  const scope = useMemo(
    () =>
      answers.length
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
  let plot: { x: number[]; series: Parameters<typeof Plot>[0]['series']; bars: boolean } = {
    x: [],
    series: [],
    bars: false,
  };
  if (tab === 'distance' && curves) {
    plot = {
      x: seconds,
      series: [
        { label: t('scopeGraphs.r'), values: curves.r_mm, color: 'var(--series-teal)', line: true },
        { label: t('analysis.x'), values: curves.x_mm, color: 'var(--series-blue)', line: true },
        { label: t('analysis.y'), values: curves.y_mm, color: 'var(--series-amber)', line: true },
        ...modelSeries((m) => m.curves.r_mm),
      ],
      bars: false,
    };
    caption = t('scopeGraphs.shots', { n: Math.max(0, ...curves.n) });
  } else if (tab === 'coordination' && curves) {
    const range = coordinationRange(curves.offsets_ms);
    plot = {
      x: seconds,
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
      series: [
        { label: t('analysis.speed'), values: curves.speed_mm_s, color: 'var(--series-blue)', line: true },
        ...modelSeries((m) => m.curves.speed_mm_s),
      ],
      bars: false,
    };
  } else if (tab === 'intervals') {
    const bars = intervalBars(shots);
    plot = {
      x: bars.map((bar) => bar.x),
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
    };
  } else if (tab === 'probability' && chance) {
    plot = {
      x: chance.shares.map((share) => share.score),
      series: [
        {
          label: t('scopeGraphs.share'),
          values: chance.shares.map((share) => share.share_pct),
          color: 'var(--series-green)',
        },
      ],
      bars: true,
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
            {sessions.map((item) => (
              <option key={item.id} value={item.id}>
                {item.title}
              </option>
            ))}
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
      {caption && <p className="analysis-charts-caption">{caption}</p>}
      <Plot label={t(`scopeGraphs.tab.${tab}`)} x={plot.x} series={plot.series} bars={plot.bars} />
    </section>
  );
}
