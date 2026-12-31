import { useCanvasRevision } from './canvasRestore';
import { useEffect, useMemo, useRef } from 'react';
import uPlot from 'uplot';
import 'uplot/dist/uPlot.min.css';
import { RotateCcw } from 'lucide-react';
import type { Shot } from './types';
import type { ShiftPoint, TimelinePoint } from './analysisPreferences';
import { useAnalysisPreferences } from './analysisPreferences';
import { t } from './i18n';
import { shotTenths, useScoreMode } from './scoreMode';
import TimelineLanes from './TimelineLanes';
import { historyLanes, type Lane, type Range, type ShotAudio } from './laneData';
import { canvasColor, chartColors, useShownTheme } from './theme';
import type { Playhead } from './playhead';
import { useLatest } from './useLatest';
import { legendNumber } from './chartNumbers';

interface PlotData {
  x: number[];
  series: { label: string; color: string; values: (number | null)[] }[];
  times?: number[];
  shotNumbers?: number[];
}
function Chart({
  label,
  xLabel,
  yLabel,
  data,
  scoreAxis = false,
  onSeek,
  onShot,
}: {
  label: string;
  xLabel: string;
  yLabel: string;
  data: PlotData;
  scoreAxis?: boolean;
  onSeek?: (at: number) => void;
  onShot?: (number: number) => void;
}) {
  const host = useRef<HTMLDivElement>(null);
  const instance = useRef<uPlot | null>(null);
  const callbacks = useLatest({ onSeek, onShot });
  const theme = useShownTheme();
  const revision = useCanvasRevision();
  useEffect(() => {
    if (!host.current || !data.x.length) return;
    const arrays: uPlot.AlignedData = [data.x, ...data.series.map((series) => series.values)];
    const plot = new uPlot(
      {
        width: Math.max(240, host.current.clientWidth),
        height: 230,
        scales: { x: { time: false } },
        legend: { show: true },
        cursor: { drag: { x: true, y: false, setScale: true } },
        axes: [
          {
            label: xLabel,
            stroke: chartColors().axis,
            grid: { show: false },
            values: (_plot, values) => values.map((value) => value.toFixed(1)),
          },
          {
            label: yLabel,
            stroke: chartColors().axis,
            grid: { stroke: chartColors().grid, width: 1 },
            values: (_plot, values) => values.map((value) => (scoreAxis ? value / 10 : value).toFixed(1)),
          },
        ],
        series: [
          { value: legendNumber },
          ...data.series.map((series) => ({
            label: series.label,
            stroke: canvasColor(series.color),
            width: 1.6,
            spanGaps: false,
            points: { show: data.x.length < 80, size: 5 },
            value: (_plot: uPlot, value: number | null) =>
              value === null ? '--' : (scoreAxis ? value / 10 : value).toFixed(2),
          })),
        ],
        hooks: {
          draw: [
            (plot) => {
              if (!data.times || !data.x.length || data.x[0] > 0 || data.x[data.x.length - 1] < 0) return;
              const x = plot.valToPos(0, 'x', true);
              const context = plot.ctx;
              context.save();
              context.strokeStyle = canvasColor('var(--chart-mark)');
              context.lineWidth = 1;
              context.setLineDash([4, 4]);
              context.beginPath();
              context.moveTo(x, plot.bbox.top);
              context.lineTo(x, plot.bbox.top + plot.bbox.height);
              context.stroke();
              context.restore();
            },
          ],
          setCursor: [
            (plot) => {
              const index = plot.cursor.idx;
              if (index !== null && index !== undefined && data.times?.[index] !== undefined)
                callbacks.current.onSeek?.(data.times[index]);
            },
          ],
          ready: [
            (plot) => {
              plot.over.addEventListener('click', () => {
                const index = plot.cursor.idx;
                if (index !== null && index !== undefined && data.shotNumbers?.[index] !== undefined)
                  callbacks.current.onShot?.(data.shotNumbers[index]);
              });
            },
          ],
        },
      },
      arrays,
      host.current,
    );
    instance.current = plot;
    const observer = new ResizeObserver(() => {
      if (host.current) plot.setSize({ width: Math.max(240, host.current.clientWidth), height: 230 });
    });
    observer.observe(host.current);
    return () => {
      observer.disconnect();
      instance.current = null;
      plot.destroy();
    };
  }, [data, label, xLabel, yLabel, scoreAxis, theme, revision, callbacks]);
  return (
    <section
      className="analysis-graph"
      aria-label={t('analysis.graph', { label })}
      data-graph-points={data.x.length}
    >
      <header>
        <h3>{label}</h3>
        <span>
          {xLabel} / {yLabel}
        </span>
        <button
          className="button button-secondary icon-button"
          aria-label={t('analysis.resetGraphZoom', { label })}
          title={t('analysis.resetGraphZoomTitle')}
          onClick={() =>
            instance.current?.setData([data.x, ...data.series.map((series) => series.values)], true)
          }
        >
          <RotateCcw size={14} />
        </button>
      </header>
      {data.x.length ? (
        <div ref={host} className="plot-host" role="img" aria-label={t('analysis.plottedData', { label })} />
      ) : (
        <p className="history-empty">{t('analysis.noRecordedSamplesInterval')}</p>
      )}
    </section>
  );
}

/** Synchronised History lanes (FR-REP-003) instead of separate charts. */
export interface LaneOptions {
  shotUs: number;
  audio: ShotAudio | null;
  /** The lanes of the sensors of the session (FR-SEN-010). */
  sensors: Lane[];
  target: object | null;
  projectileMm: number;
  /** The replay playhead: absolute time (µs) or `null`. */
  playhead: Playhead;
  /** Absolute brush window (µs) or `null`. */
  brush: { from_us: number; to_us: number } | null;
  onBrush: (brush: { from_us: number; to_us: number } | null) => void;
}

const LANE_GRAPHS = ['distance', 'xy', 'speed'];

export default function AnalysisGraphs({
  shots,
  timeline,
  shift,
  onSeek,
  onShot,
  lanes,
}: {
  shots: Shot[];
  timeline?: TimelinePoint[];
  shift?: ShiftPoint[];
  onSeek?: (at: number) => void;
  onShot?: (number: number) => void;
  lanes?: LaneOptions;
}) {
  const [preferences] = useAnalysisPreferences();
  const shotUs = lanes?.shotUs ?? 0;
  const laneAudio = lanes?.audio ?? null;
  const sensorLanes = lanes?.sensors;
  // Each read of an open session gives a new target object with the same
  // values. New lanes would reset the zoom of the user, so compare values.
  const laneTargetJson = JSON.stringify(lanes?.target ?? null);
  const projectileMm = lanes?.projectileMm ?? 0;
  const visibleKey = preferences.visible_graphs.join('|');
  const hasLanes = lanes !== undefined;
  const laneData = useMemo(() => {
    if (!hasLanes || !timeline) return null;
    const target = JSON.parse(laneTargetJson) as object | null;
    const own = historyLanes({ timeline, audio: laneAudio, shotUs, target, projectileMm }).filter(
      (lane) => lane.id === 'audio' || preferences.visible_graphs.includes(lane.id),
    );
    return [...own, ...(sensorLanes ?? [])];
    // `visibleKey` stands for `preferences.visible_graphs`.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [hasLanes, timeline, laneAudio, sensorLanes, shotUs, laneTargetJson, projectileMm, visibleKey]);
  const toRelative = (us: number) => (us - shotUs) / 1_000_000;
  const toAbsolute = (s: number) => Math.round(shotUs + s * 1_000_000);
  const [scoreMode] = useScoreMode();
  const sessionSignature = shots.map((shot) => `${shot.number}:${shot.t_us}:${shot.score_tenths}`).join('|');
  const graphs = useMemo(() => {
    const session: PlotData = {
      x: shots.map((shot) => shot.t_us / 1_000_000),
      series: [
        {
          label: t('analysis.shotScore'),
          color: 'var(--series-amber)',
          values: shots.map((shot) => shotTenths(shot, scoreMode)),
        },
      ],
      shotNumbers: shots.map((shot) => shot.number),
    };
    const interval: PlotData = {
      x: shots.slice(1).map((shot) => shot.t_us / 1_000_000),
      series: [
        {
          label: t('analysis.interval'),
          color: 'var(--series-teal)',
          values: shots.slice(1).map((shot, index) => (shot.t_us - shots[index].t_us) / 1_000_000),
        },
      ],
      shotNumbers: shots.slice(1).map((shot) => shot.number),
    };
    const make = (definitions: { key: keyof TimelinePoint; label: string; color: string }[]): PlotData => {
      const data: PlotData = {
        x: [],
        times: [],
        series: definitions.map((definition) => ({
          label: definition.label,
          color: definition.color,
          values: [],
        })),
      };
      for (const [index, point] of (timeline ?? []).entries()) {
        if (index > 0 && point.break_before) {
          data.x.push(point.relative_s);
          data.times?.push(point.t_us);
          for (const series of data.series) series.values.push(null);
        }
        data.x.push(point.relative_s);
        data.times?.push(point.t_us);
        definitions.forEach((definition, index) => {
          const value = point[definition.key];
          data.series[index].values.push(typeof value === 'number' ? value : null);
        });
      }
      return data;
    };
    return {
      score_time: session,
      intervals: interval,
      distance: make([{ key: 'distance_mm', label: t('analysis.distance'), color: 'var(--series-teal)' }]),
      speed: make([
        { key: 'speed_smooth_mm_s', label: t('analysis.speedSmoothed'), color: 'var(--series-blue)' },
        { key: 'speed_mm_s', label: t('analysis.rawSampleSpeed'), color: 'var(--series-raw)' },
      ]),
      xy: make([
        { key: 'x_mm', label: t('analysis.x'), color: 'var(--series-blue)' },
        { key: 'y_mm', label: t('analysis.y'), color: 'var(--series-amber)' },
      ]),
      score: make([{ key: 'score_tenths', label: t('analysis.aimScore'), color: 'var(--series-green)' }]),
      shift: {
        x: (shift ?? []).map((point) => point.offset_ms),
        series: [
          {
            label: t('analysis.scoreShiftedRelease'),
            color: 'var(--series-violet)',
            values: (shift ?? []).map((point) => point.score_tenths),
          },
        ],
      },
    } as Record<string, PlotData>;
    // `sessionSignature` is the value-equality key for `shots`; the parent
    // passes a new array on every poll even when no shot changed.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [sessionSignature, timeline, shift, scoreMode]);
  const definitions = [
    ['score_time', t('analysis.scoreVsTime'), t('analysis.sessionTimeS'), t('analysis.score'), true],
    ['intervals', t('analysis.shotIntervals'), t('analysis.sessionTimeS'), t('analysis.intervalS'), false],
    ['distance', t('analysis.distanceCenter'), t('analysis.timeShotS'), t('analysis.distanceMm'), false],
    ['speed', t('analysis.speed'), t('analysis.timeShotS'), t('analysis.speedMmS'), false],
    ['xy', t('analysis.xYPosition'), t('analysis.timeShotS'), t('analysis.positionMm'), false],
    ['score', t('analysis.aimScore'), t('analysis.timeShotS'), t('analysis.score'), true],
    ['shift', t('analysis.shotTimingShift'), t('analysis.releaseOffsetMs'), t('analysis.score'), true],
  ] as const;
  const laneBrush: Range | null = lanes?.brush
    ? [toRelative(lanes.brush.from_us), toRelative(lanes.brush.to_us)]
    : null;
  return (
    <div className="analysis-graphs">
      {laneData && lanes && (
        <TimelineLanes
          lanes={laneData}
          playhead={lanes.playhead}
          shotUs={shotUs}
          brush={laneBrush}
          onBrush={(window) =>
            lanes.onBrush(window ? { from_us: toAbsolute(window[0]), to_us: toAbsolute(window[1]) } : null)
          }
          onSeek={(x) => onSeek?.(toAbsolute(x))}
        />
      )}
      {definitions
        .filter(
          ([key]) =>
            preferences.visible_graphs.includes(key) &&
            (key === 'score_time' || key === 'intervals' || timeline) &&
            !(laneData && LANE_GRAPHS.includes(key)),
        )
        .map(([key, label, xLabel, yLabel, scoreAxis]) => (
          <Chart
            key={key}
            label={label}
            xLabel={xLabel}
            yLabel={yLabel}
            data={graphs[key]}
            scoreAxis={scoreAxis}
            onSeek={key === 'shift' ? undefined : onSeek}
            onShot={onShot}
          />
        ))}
    </div>
  );
}
