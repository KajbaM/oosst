import { useCanvasRevision } from './canvasRestore';
import { useDisplayPreferences } from './displayPreferences';
import { useEffect, useMemo, useRef, useState } from 'react';
import { group_summary_json } from '../pkg/oosst_wasm';
import { defaultAt, enumAt } from './settingsSchema';
import { seriesShots, seriesTitle, sessionStatistics, shotLabel, type Phases } from './shotNumbers';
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
import { boolCodec, enumCodec, jsonCodec, useViewSetting } from './viewSettings';
import { fitZoom } from './zoom';
import './CompositeView.css';
import { t } from './i18n';
import { fixed } from './decimalText';

type Scope = 'series' | 'session' | 'custom';
const scopeCodec = enumCodec<Scope>(['series', 'session', 'custom']);
const OVERLAYS = enumAt<GroupOverlayKind>('display.group_overlay');
const overlayCodec = jsonCodec(
  (value): value is GroupOverlayKind[] =>
    Array.isArray(value) && value.every((item) => OVERLAYS.includes(item as GroupOverlayKind)),
);
const LABELS: Record<GroupOverlayKind, string> = {
  mpi: t('composite.mpi'),
  enclosing_circle: t('composite.enclosingCircle'),
  extreme_spread: t('composite.extremeSpread'),
  r50: t('composite.r50'),
};

interface Props {
  shots: Shot[];
  /** The phases of the session summary, for the phase number of a series. */
  phases?: Phases;
  target: Target | null;
}

const mm = (value: number | null | undefined) => (typeof value === 'number' ? fixed(value, 1) : '--');

/**
 * Composite (FR-COACH-003, docs/13 §5.2): the shots of series n, the
 * session or a custom selection with the group overlays from the core
 * (`group_summary_json`): MPI cross, minimum enclosing circle, extreme
 * spread line and R50 circle.
 */
export default function CompositeView({ shots, phases, target }: Props) {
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
  const [pickedSeries, setSeries] = useState(0);
  const [picked, setPicked] = useState<number[]>([]);
  // 0 selects the series of the newest shot. An undo can remove the selected series.
  const series = statistics.series.some((item) => item.number === pickedSeries) ? pickedSeries : 0;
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
  // "Centre on MPI" (docs/13 §6.3): a display-only shift of the group so
  // its MPI is at the target centre. Scores and the stats do not change.
  const [centerMpi, setCenterMpi] = useViewSetting('composite', 'center_mpi', boolCodec, false);
  const shifted = centerMpi && typeof group.mpi_x_mm === 'number' && typeof group.mpi_y_mm === 'number';
  const shown = useMemo(
    () =>
      shifted
        ? scoped.map((shot) => ({
            ...shot,
            x_mm: shot.x_mm - (group.mpi_x_mm ?? 0),
            y_mm: shot.y_mm - (group.mpi_y_mm ?? 0),
          }))
        : scoped,
    [scoped, group, shifted],
  );
  const shownGroup = useMemo(
    () => (shifted ? (JSON.parse(group_summary_json(JSON.stringify(shown))) as GroupGeometry) : group),
    [shown, group, shifted],
  );
  const [display] = useDisplayPreferences();
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const revision = useCanvasRevision();
  const overlaySet = useMemo(() => new Set(overlays), [overlays]);
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || !target) return;
    const pixels = Math.round((canvas.clientWidth || 240) * (window.devicePixelRatio || 1));
    const context = prepareCanvas(canvas, Math.max(120, pixels));
    if (!context) return;
    const outer = Math.max(...target.rings.map((ring) => ring.diameter_mm));
    const view = { centerX: 400, centerY: 400, scale: (520 / outer) * fitZoom(target, 'fit_black') };
    drawTargetFace(context, target, view, {
      paper: '#edece5',
      showRings: display.show_rings,
      showInnerTen: display.show_inner_ten,
      showNumbers: display.show_ring_numbers,
    });
    drawGroupOverlay(context, view, shownGroup, shown, overlaySet);
    drawShots(context, view, target, shown, { highlight: null });
    drawCentre(context, view);
  }, [target, shown, shownGroup, overlaySet, display, revision]);
  return (
    <section className="composite-view" aria-label={t('composite.composite')}>
      <div className="composite-controls">
        <select
          aria-label={t('composite.compositeScope')}
          data-setting-key="display.scope"
          value={scope}
          onChange={(event) => setScope(event.target.value as Scope)}
        >
          <option value="series">{t('composite.series')}</option>
          <option value="session">{t('composite.session')}</option>
          <option value="custom">{t('composite.customSelection')}</option>
        </select>
        {scope === 'series' && (
          <select
            aria-label={t('composite.compositeSeries')}
            value={series}
            onChange={(event) => setSeries(Number(event.target.value))}
          >
            <option value={0}>{t('composite.currentSeries')}</option>
            {statistics.series.map((item) => (
              <option key={item.number} value={item.number}>
                {seriesTitle(item, statistics.series, phases, false)}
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
        <label className="composite-toggle">
          <input
            type="checkbox"
            checked={centerMpi}
            onChange={(event) => setCenterMpi(event.target.checked)}
          />
          {t('composite.centerOnMpi')}
        </label>
      </div>
      {scope === 'custom' && (
        <div className="composite-picks" role="group" aria-label={t('composite.selectedShots')}>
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
          aria-label={t('composite.compositeTargetGroupOverlays')}
          data-shots={scoped.length}
          data-overlays={[...overlays].sort().join(',')}
          data-mpi-x={group.mpi_x_mm ?? ''}
          data-shown-mpi-x={shownGroup.mpi_x_mm ?? ''}
          data-center-mpi={shifted}
          data-mec-r={group.enclosing_circle?.r_mm ?? ''}
          data-es-pair={group.extreme_spread_pair?.join(',') ?? ''}
        />
        <dl className="composite-stats">
          <div>
            <dt>{t('composite.shots')}</dt>
            <dd>{group.shots}</dd>
          </div>
          <div>
            <dt>{t('composite.mpiXY')}</dt>
            <dd>
              {mm(group.mpi_x_mm)} / {mm(group.mpi_y_mm)}
            </dd>
          </div>
          <div>
            <dt>{t('composite.extremeSpread')}</dt>
            <dd data-stat="es">{mm(group.extreme_spread_mm)}</dd>
          </div>
          <div>
            <dt>{t('composite.enclosing')}</dt>
            <dd data-stat="mec">
              {group.enclosing_circle ? (group.enclosing_circle.r_mm * 2).toFixed(1) : '--'}
            </dd>
          </div>
          <div>
            <dt>{t('composite.meanRadius')}</dt>
            <dd>{mm(group.mean_radius_mm)}</dd>
          </div>
          <div>
            <dt>{t('composite.r50')}</dt>
            <dd data-stat="r50">{mm(group.r50_mm)}</dd>
          </div>
        </dl>
      </div>
    </section>
  );
}
