import { useEffect, useMemo, useRef, useState } from 'react';
import { group_summary_json } from '../pkg/oosst_wasm';
import { defaultAt, enumAt } from './settingsSchema';
import { seriesShots, seriesTitle, sessionStatistics, shotLabel } from './shotNumbers';
import {
  OVERLAY_COLORS,
  drawCentre,
  drawGroupOverlay,
  drawShots,
  drawTargetFace,
  prepareCanvas,
  type GroupGeometry,
  type GroupOverlayKind,
} from './targetRenderer';
import type { Shot, Target } from './types';
import { enumCodec, jsonCodec, useViewSetting } from './viewSettings';
import { fitZoom } from './zoom';
import './CompositeView.css';

type Scope = 'series' | 'session' | 'custom';
const scopeCodec = enumCodec<Scope>(['series', 'session', 'custom']);
const OVERLAYS = enumAt<GroupOverlayKind>('display.group_overlay');
const overlayCodec = jsonCodec(
  (value): value is GroupOverlayKind[] =>
    Array.isArray(value) && value.every((item) => OVERLAYS.includes(item as GroupOverlayKind)),
);
const LABELS: Record<GroupOverlayKind, string> = {
  mpi: 'MPI',
  enclosing_circle: 'Enclosing circle',
  extreme_spread: 'Extreme spread',
  r50: 'R50',
};

interface Props {
  shots: Shot[];
  target: Target | null;
}

const mm = (value: number | null | undefined) => (typeof value === 'number' ? value.toFixed(1) : '--');

/**
 * Composite (FR-COACH-003, docs/13 §5.2): the shots of series n, the
 * session or a custom selection with the group overlays from the core
 * (`group_summary_json`): MPI cross, minimum enclosing circle, extreme
 * spread line and R50 circle.
 */
export default function CompositeView({ shots, target }: Props) {
  const [scope, setScope] = useViewSetting<Scope>(
    'composite',
    'scope',
    scopeCodec,
    defaultAt<Scope>('display.scope'),
  );
  const [overlays, setOverlays] = useViewSetting(
    'live',
    'group_overlay',
    overlayCodec,
    defaultAt<GroupOverlayKind[]>('display.group_overlay'),
  );
  // Series come from the core (session actor `series_index`, FR-SES-007).
  const statistics = useMemo(() => sessionStatistics(shots), [shots]);
  const groups = useMemo(() => seriesShots(shots, statistics), [shots, statistics]);
  const [series, setSeries] = useState(0);
  const [picked, setPicked] = useState<number[]>([]);
  // 0 selects the series of the newest shot.
  const currentSeries = series || statistics.trend.points.at(-1)?.series || 1;
  const scoped = useMemo(
    () =>
      scope === 'session'
        ? shots
        : scope === 'series'
          ? (groups[currentSeries - 1] ?? [])
          : shots.filter((shot) => picked.includes(shot.number)),
    [shots, groups, scope, currentSeries, picked],
  );
  const group = useMemo(
    () => JSON.parse(group_summary_json(JSON.stringify(scoped))) as GroupGeometry,
    [scoped],
  );
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const overlaySet = useMemo(() => new Set(overlays), [overlays]);
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || !target) return;
    const pixels = Math.round((canvas.clientWidth || 240) * (window.devicePixelRatio || 1));
    const context = prepareCanvas(canvas, Math.max(120, pixels));
    if (!context) return;
    const outer = Math.max(...target.rings.map((ring) => ring.diameter_mm));
    const view = { centerX: 400, centerY: 400, scale: (520 / outer) * fitZoom(target, 'fit_black') };
    drawTargetFace(context, target, view, { paper: '#edece5', showRings: true });
    drawGroupOverlay(context, view, group, scoped, overlaySet);
    drawShots(context, view, target, scoped, { highlight: null });
    drawCentre(context, view);
  }, [target, scoped, group, overlaySet]);
  return (
    <section className="composite-view" aria-label="Composite">
      <div className="composite-controls">
        <select
          aria-label="Composite scope"
          value={scope}
          onChange={(event) => setScope(event.target.value as Scope)}
        >
          <option value="series">Series</option>
          <option value="session">Session</option>
          <option value="custom">Custom selection</option>
        </select>
        {scope === 'series' && (
          <select
            aria-label="Composite series"
            value={series}
            onChange={(event) => setSeries(Number(event.target.value))}
          >
            <option value={0}>Current series</option>
            {statistics.series.map((item) => (
              <option key={item.number} value={item.number}>
                {seriesTitle(item)}
              </option>
            ))}
          </select>
        )}
        {OVERLAYS.map((overlay) => (
          <label key={overlay} className="composite-toggle">
            <input
              type="checkbox"
              checked={overlaySet.has(overlay)}
              onChange={(event) =>
                setOverlays(
                  event.target.checked ? [...overlays, overlay] : overlays.filter((item) => item !== overlay),
                )
              }
            />
            <i style={{ backgroundColor: OVERLAY_COLORS[overlay] }} />
            {LABELS[overlay]}
          </label>
        ))}
      </div>
      {scope === 'custom' && (
        <div className="composite-picks" role="group" aria-label="Selected shots">
          {shots.map((shot) => (
            <button
              key={shot.number}
              type="button"
              aria-pressed={picked.includes(shot.number)}
              onClick={() =>
                setPicked((current) =>
                  current.includes(shot.number)
                    ? current.filter((number) => number !== shot.number)
                    : [...current, shot.number],
                )
              }
            >
              {shotLabel(shot, false)}
            </button>
          ))}
        </div>
      )}
      <div className="composite-body">
        <canvas
          ref={canvasRef}
          className="composite-canvas"
          aria-label="Composite target with group overlays"
          data-shots={scoped.length}
          data-overlays={[...overlays].sort().join(',')}
          data-mpi-x={group.mpi_x_mm ?? ''}
          data-mec-r={group.enclosing_circle?.r_mm ?? ''}
          data-es-pair={group.extreme_spread_pair?.join(',') ?? ''}
        />
        <dl className="composite-stats">
          <div>
            <dt>Shots</dt>
            <dd>{group.shots}</dd>
          </div>
          <div>
            <dt>MPI x/y</dt>
            <dd>
              {mm(group.mpi_x_mm)} / {mm(group.mpi_y_mm)}
            </dd>
          </div>
          <div>
            <dt>Extreme spread</dt>
            <dd data-stat="es">{mm(group.extreme_spread_mm)}</dd>
          </div>
          <div>
            <dt>Enclosing Ø</dt>
            <dd data-stat="mec">
              {group.enclosing_circle ? (group.enclosing_circle.r_mm * 2).toFixed(1) : '--'}
            </dd>
          </div>
          <div>
            <dt>Mean radius</dt>
            <dd>{mm(group.mean_radius_mm)}</dd>
          </div>
          <div>
            <dt>R50</dt>
            <dd data-stat="r50">{mm(group.r50_mm)}</dd>
          </div>
        </dl>
      </div>
    </section>
  );
}
