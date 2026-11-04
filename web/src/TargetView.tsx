import { useEffect, useMemo, useRef, useState } from 'react';
import { Maximize, Pause, Play, RotateCcw, ZoomIn, ZoomOut } from 'lucide-react';
import { group_summary_json } from '../pkg/oosst_wasm';
import { useDisplayPreferences, useTracePalette, type DisplayPreferences } from './displayPreferences';
import { formatScore } from './score';
import type { AimPoint, GradientLegend, LiveMetrics, Shot, Target, TraceRender } from './types';

interface Props {
  target: Target | null;
  trace: TraceRender | null;
  shots: Shot[];
  renderReplay: (at: number, classic: boolean) => TraceRender | null;
  recorded?: boolean;
  selectedShotNumber?: number | null;
  renderStyled?: (
    settings: DisplayPreferences,
    at: number | null,
    centerX: number,
    centerY: number,
    classic: boolean,
  ) => TraceRender | null;
  externalPlayhead?: number | null;
  /** Control-window metrics: draws the average aiming point (AAP) cross. */
  live?: LiveMetrics | null;
  /** Shot placement correction mode: clicks and drags move `point`. */
  correction?: { shotNumber: number; point: AimPoint; onPoint: (point: AimPoint) => void } | null;
}

type GroupCenter = { mpi_x_mm: number | null; mpi_y_mm: number | null };
const groupCenter = (shots: Shot[]) => JSON.parse(group_summary_json(JSON.stringify(shots))) as GroupCenter;

function GradientBar({ gradient }: { gradient: GradientLegend }) {
  const background = `linear-gradient(90deg, ${gradient.stops
    .map((stop) => `${stop.color} ${(stop.offset * 100).toFixed(1)}%`)
    .join(', ')})`;
  return (
    <span
      className="gradient-legend"
      aria-label={`${gradient.title} scale 0 to ${gradient.max.toFixed(1)} ${gradient.unit}`}
    >
      <span className="gradient-title">
        {gradient.title} ({gradient.unit})
      </span>
      <span className="gradient-scale">
        <span className="gradient-bar" style={{ background }} />
        {gradient.ticks.map((tick) => (
          <span key={tick.label} className="gradient-tick" style={{ left: `${tick.offset * 100}%` }}>
            {tick.label}
          </span>
        ))}
      </span>
      <span className="gradient-max">max {gradient.max.toFixed(gradient.max < 10 ? 1 : 0)}</span>
    </span>
  );
}

export default function TargetView({
  target,
  trace,
  shots,
  renderReplay,
  recorded = false,
  selectedShotNumber,
  renderStyled,
  externalPlayhead,
  live,
  correction,
}: Props) {
  // Drawing transform of the last frame, for canvas → target mm conversion.
  const geometry = useRef({ centerX: 400, centerY: 400, scale: 1 });
  const correcting = useRef(false);
  const [display, setDisplay] = useDisplayPreferences();
  const [palette, setPalette] = useTracePalette();
  const classic = palette === 'classic';
  const [canvasSize, setCanvasSize] = useState(520);
  const [series, setSeries] = useState(0);
  const [pickedShot, setPickedShot] = useState(0);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const [showGhost, setShowGhost] = useState(
    () => localStorage.getItem('oosst.v1.view.live.ghost') !== 'false',
  );
  const [autoReplay, setAutoReplay] = useState(
    () => localStorage.getItem('oosst.v1.view.live.auto_replay') !== 'false',
  );
  const [zoom, setZoom] = useState(() => {
    const stored = Number(localStorage.getItem('oosst.v1.view.live.zoom') ?? 1);
    return Number.isFinite(stored) ? Math.max(0.5, Math.min(8, stored)) : 1;
  });
  const zoomRef = useRef(zoom);
  const [pan, setPan] = useState({ x: 0, y: 0 });
  const pointers = useRef(new Map<number, { x: number; y: number }>());
  const [playhead, setPlayhead] = useState<number | null>(null);
  const [playing, setPlaying] = useState(false);
  const [speed, setSpeed] = useState(() => {
    const stored = Number(localStorage.getItem('oosst.v1.view.live.replay_speed') ?? 1);
    return [0.25, 0.5, 1, 2, 4].includes(stored) ? stored : 1;
  });
  const autoReplayTimer = useRef<number | undefined>(undefined);
  const first = trace?.first_t_us ?? 0;
  const last = trace?.last_t_us ?? first;
  const canReplay = Boolean(trace?.finished && trace.points > 1 && last > first);
  const selectedNumber = pickedShot || selectedShotNumber || shots.at(-1)?.number || 1;
  const currentSeries = series || Math.floor((selectedNumber - 1) / 10) + 1;
  const scopedShots = useMemo(
    () =>
      shots.filter(
        (shot) =>
          display.shot_scope === 'all' ||
          (display.shot_scope === 'last' && shot.number === shots.at(-1)?.number) ||
          (display.shot_scope === 'selected' && shot.number === selectedNumber) ||
          (display.shot_scope === 'series' && Math.floor((shot.number - 1) / 10) + 1 === currentSeries),
      ),
    [shots, display.shot_scope, selectedNumber, currentSeries],
  );
  // Group colouring uses the shown group; with markers hidden, the session.
  const group = useMemo(
    () => groupCenter(display.shot_scope === 'none' ? shots : scopedShots),
    [scopedShots, shots, display.shot_scope],
  );
  // The MPI cross is the session MPI: the absolute-ten centre of 10a0.
  const sessionGroup = useMemo(() => groupCenter(shots), [shots]);
  const displayTrace =
    renderStyled?.(display, playhead, group.mpi_x_mm ?? 0, group.mpi_y_mm ?? 0, classic) ??
    (playhead === null ? trace : (renderReplay(playhead, classic) ?? trace));
  const colorChoice = display.color_mode === 'time' ? palette : display.color_mode;

  function changeZoom(next: number, anchor = { x: 0, y: 0 }) {
    const bounded = Math.max(0.5, Math.min(8, next));
    const ratio = bounded / zoomRef.current;
    zoomRef.current = bounded;
    setZoom(bounded);
    setPan((pan) => ({ x: anchor.x + (pan.x - anchor.x) * ratio, y: anchor.y + (pan.y - anchor.y) * ratio }));
    localStorage.setItem('oosst.v1.view.live.zoom', String(bounded));
  }

  function fitTarget() {
    changeZoom(1);
    setPan({ x: 0, y: 0 });
  }
  function cancelAutoReplay() {
    window.clearTimeout(autoReplayTimer.current);
    autoReplayTimer.current = undefined;
  }
  useEffect(() => {
    if (externalPlayhead != null) {
      cancelAutoReplay();
      setPlaying(false);
      setPlayhead(externalPlayhead);
    }
  }, [externalPlayhead]);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const wheel = (event: WheelEvent) => {
      event.preventDefault();
      const bounds = canvas.getBoundingClientRect();
      changeZoom(zoomRef.current * Math.exp(-event.deltaY * 0.001), {
        x: ((event.clientX - bounds.left) * 800) / bounds.width - 400,
        y: ((event.clientY - bounds.top) * 800) / bounds.height - 400,
      });
    };
    canvas.addEventListener('wheel', wheel, { passive: false });
    return () => canvas.removeEventListener('wheel', wheel);
  }, []);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || typeof ResizeObserver === 'undefined') return;
    const observer = new ResizeObserver(([entry]) => {
      const width = Math.round(entry.contentRect.width);
      if (width > 0) setCanvasSize(width);
    });
    observer.observe(canvas);
    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    setPan({ x: 0, y: 0 });
  }, [target?.id]);

  useEffect(() => {
    setPlayhead(null);
    setPlaying(false);
  }, [trace?.first_t_us, target?.id]);

  useEffect(() => {
    if (!autoReplay || !canReplay || trace?.shot_t_us == null) return;
    autoReplayTimer.current = window.setTimeout(() => {
      setPlayhead(first);
      setPlaying(true);
    }, 1000);
    return cancelAutoReplay;
  }, [autoReplay, canReplay, first, trace?.shot_t_us]);

  useEffect(() => {
    if (!playing) return;
    const start = playhead ?? first;
    const started = performance.now();
    let frame = 0;
    const step = (now: number) => {
      const at = Math.min(last, start + (now - started) * 1000 * speed);
      setPlayhead(at);
      if (at >= last) setPlaying(false);
      else frame = requestAnimationFrame(step);
    };
    frame = requestAnimationFrame(step);
    return () => cancelAnimationFrame(frame);
    // Playback starts from the playhead at the moment Play is pressed; the
    // animation itself advances the playhead, so it must not restart the loop.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [playing, first, last, speed]);

  useEffect(() => {
    const canvas = canvasRef.current;
    const context = canvas?.getContext('2d');
    if (!canvas || !context || !target) return;

    // Drawing uses 800 logical units; the bitmap follows the displayed size.
    const size = 800;
    const pixels = Math.max(200, Math.round(canvasSize * (window.devicePixelRatio || 1)));
    canvas.width = pixels;
    canvas.height = pixels;
    context.setTransform(pixels / size, 0, 0, pixels / size, 0, 0);
    context.clearRect(0, 0, size, size);

    const center = size / 2;
    const centerX = center + pan.x;
    const centerY = center + pan.y;
    const outerDiameter = Math.max(...target.rings.map((ring) => ring.diameter_mm));
    const halfWidth = trace?.canvas_half_width_mm ?? 0;
    const scale = (halfWidth > 0 ? 400 / halfWidth : 520 / outerDiameter) * zoom;
    const cardRadius = (Math.min(target.card.width_mm, target.card.height_mm) * scale) / 2;
    context.fillStyle = display.paper_color;
    context.fillRect(0, 0, size, size);
    context.fillRect(
      centerX - cardRadius - 44,
      centerY - cardRadius - 44,
      (cardRadius + 44) * 2,
      (cardRadius + 44) * 2,
    );

    context.fillStyle = '#171a18';
    context.beginPath();
    context.arc(centerX, centerY, (target.black.diameter_mm * scale) / 2, 0, Math.PI * 2);
    context.fill();
    context.strokeStyle = '#323733';
    context.lineWidth = 1.4;
    for (const ring of display.show_rings
      ? [...target.rings].sort((a, b) => b.diameter_mm - a.diameter_mm)
      : []) {
      context.beginPath();
      context.arc(centerX, centerY, (ring.diameter_mm * scale) / 2, 0, Math.PI * 2);
      context.stroke();
    }
    if (target.id === 'issf_10m_air_rifle' || target.id === 'issf_50m_rifle') {
      context.fillStyle = display.paper_color;
      context.beginPath();
      context.arc(centerX, centerY, (target.inner_ten.reference_diameter_mm * scale) / 2, 0, Math.PI * 2);
      context.fill();
    }

    geometry.current = { centerX, centerY, scale };
    const toCanvas = ({ x_mm, y_mm }: AimPoint) => ({
      x: centerX + x_mm * scale,
      y: centerY - y_mm * scale,
    });
    const drawSegments = (segments: TraceRender['segments']) => {
      for (const segment of segments) {
        context.beginPath();
        const from = toCanvas(segment.from);
        const to = toCanvas(segment.to);
        context.moveTo(from.x, from.y);
        context.lineTo(to.x, to.y);
        if (display.fade_colors && segment.end_color && segment.color !== segment.end_color) {
          const gradient = context.createLinearGradient(from.x, from.y, to.x, to.y);
          gradient.addColorStop(0, segment.color);
          gradient.addColorStop(1, segment.end_color);
          context.strokeStyle = gradient;
        } else context.strokeStyle = segment.color;
        context.lineWidth = display.line_width;
        context.lineCap = 'round';
        context.lineJoin = 'round';
        context.stroke();
      }
    };
    const ghostSegments = recorded && playhead !== null ? trace?.segments : displayTrace?.ghost_segments;
    if (showGhost && ghostSegments?.length) {
      context.save();
      context.globalAlpha = 0.3;
      drawSegments(ghostSegments);
      context.restore();
    }
    drawSegments(displayTrace?.segments ?? []);

    const visibleShots =
      playhead === null ? scopedShots : scopedShots.filter((shot) => shot.t_us <= playhead);
    for (const shot of visibleShots) {
      const point = toCanvas(shot);
      context.beginPath();
      const radius = (target.default_projectile_diameter_mm * scale) / 2;
      context.arc(point.x, point.y, radius, 0, Math.PI * 2);
      const latest = shot.number === visibleShots.at(-1)?.number;
      context.fillStyle = latest ? '#f07145' : '#7b8580';
      context.fill();
      context.strokeStyle = '#fff8ee';
      context.lineWidth = 1.5;
      context.stroke();
      context.fillStyle = '#ffffff';
      context.font = `${radius >= 10 ? 12 : 9}px sans-serif`;
      context.textAlign = 'center';
      context.textBaseline = 'middle';
      context.fillText(String(shot.number), point.x, point.y);
      if (display.show_scores) {
        const label = formatScore(shot.score_tenths);
        context.font = '12px sans-serif';
        context.textAlign = 'left';
        const labelX = point.x + radius + 5;
        const width = context.measureText(label).width + 8;
        context.fillStyle = 'rgba(20,25,22,0.85)';
        context.fillRect(labelX - 3, point.y - 9, width, 18);
        context.fillStyle = '#ffffff';
        context.fillText(label, labelX, point.y);
      }
    }

    if (displayTrace?.head) {
      const point = toCanvas(displayTrace.head);
      context.beginPath();
      context.arc(point.x, point.y, 3.5, 0, Math.PI * 2);
      context.fillStyle = displayTrace.head_color;
      context.fill();
    }

    const drawCross = (point: { x: number; y: number }, color: string, arm: number, diagonal = false) => {
      context.save();
      context.lineCap = 'round';
      for (const [stroke, width] of [
        ['rgba(12,15,13,0.85)', 4.5],
        [color, 2.2],
      ] as const) {
        context.beginPath();
        if (diagonal) {
          context.moveTo(point.x - arm, point.y - arm);
          context.lineTo(point.x + arm, point.y + arm);
          context.moveTo(point.x - arm, point.y + arm);
          context.lineTo(point.x + arm, point.y - arm);
        } else {
          context.moveTo(point.x - arm, point.y);
          context.lineTo(point.x + arm, point.y);
          context.moveTo(point.x, point.y - arm);
          context.lineTo(point.x, point.y + arm);
        }
        context.strokeStyle = stroke;
        context.lineWidth = width;
        context.stroke();
      }
      context.restore();
    };
    if (display.show_mpi && sessionGroup.mpi_x_mm !== null && sessionGroup.mpi_y_mm !== null) {
      drawCross(toCanvas({ x_mm: sessionGroup.mpi_x_mm, y_mm: sessionGroup.mpi_y_mm }), '#ffd23f', 11);
    }
    const aapVisible =
      display.show_aap &&
      live?.aap_x_mm != null &&
      live.aap_y_mm != null &&
      (playhead === null || playhead >= live.reference_t_us);
    if (aapVisible && live?.aap_x_mm != null && live.aap_y_mm != null) {
      const aap = toCanvas({ x_mm: live.aap_x_mm, y_mm: live.aap_y_mm });
      if (live.at_shot && live.shot_x_mm !== null && live.shot_y_mm !== null) {
        const shot = toCanvas({ x_mm: live.shot_x_mm, y_mm: live.shot_y_mm });
        context.save();
        context.setLineDash([5, 4]);
        context.strokeStyle = '#19c3e6';
        context.lineWidth = 1.6;
        context.beginPath();
        context.moveTo(aap.x, aap.y);
        context.lineTo(shot.x, shot.y);
        context.stroke();
        context.restore();
      }
      drawCross(aap, '#19c3e6', 8, true);
    }

    if (correction) {
      const original = shots.find((shot) => shot.number === correction.shotNumber);
      const radius = Math.max(5, (target.default_projectile_diameter_mm * scale) / 2);
      const to = toCanvas(correction.point);
      context.save();
      if (original) {
        const from = toCanvas(original);
        context.setLineDash([4, 3]);
        context.strokeStyle = '#7b8580';
        context.lineWidth = 1.5;
        context.beginPath();
        context.arc(from.x, from.y, radius, 0, Math.PI * 2);
        context.stroke();
        context.setLineDash([]);
        context.strokeStyle = '#19c3e6';
        context.lineWidth = 2;
        context.beginPath();
        context.moveTo(from.x, from.y);
        context.lineTo(to.x, to.y);
        context.stroke();
      }
      context.beginPath();
      context.arc(to.x, to.y, radius, 0, Math.PI * 2);
      context.fillStyle = 'rgba(25, 195, 230, 0.55)';
      context.fill();
      context.strokeStyle = '#ffffff';
      context.lineWidth = 2;
      context.stroke();
      context.restore();
      drawCross(to, '#19c3e6', radius + 7);
    }

    context.beginPath();
    context.moveTo(centerX - 9, centerY);
    context.lineTo(centerX + 9, centerY);
    context.moveTo(centerX, centerY - 9);
    context.lineTo(centerX, centerY + 9);
    context.strokeStyle = '#80c94e';
    context.lineWidth = 1.5;
    context.stroke();
  }, [
    canvasSize,
    correction,
    live,
    sessionGroup,
    displayTrace,
    shots,
    scopedShots,
    target,
    zoom,
    pan,
    showGhost,
    recorded,
    playhead,
    trace,
    display,
    series,
    selectedShotNumber,
  ]);

  /** Pointer position in nominal target millimetres. */
  function toTarget(event: React.PointerEvent<HTMLCanvasElement>): AimPoint {
    const bounds = event.currentTarget.getBoundingClientRect();
    const { centerX, centerY, scale } = geometry.current;
    const x = ((event.clientX - bounds.left) * 800) / bounds.width;
    const y = ((event.clientY - bounds.top) * 800) / bounds.height;
    return { x_mm: (x - centerX) / scale, y_mm: -(y - centerY) / scale };
  }
  const seriesCount = Math.max(1, Math.ceil((shots.at(-1)?.number ?? 1) / 10));
  return (
    <div className="target-view">
      <div className="target-tools target-tools-top" aria-label="Target view controls">
        <label className="tool-select">
          Trace colors
          <select
            aria-label="Trace colors"
            value={colorChoice}
            onChange={(event) => {
              const value = event.target.value;
              if (value === 'oosst' || value === 'classic') {
                setPalette(value);
                setDisplay({ color_mode: 'time' });
              } else setDisplay({ color_mode: value as DisplayPreferences['color_mode'] });
            }}
          >
            <option value="oosst">Time · OOSST</option>
            <option value="classic">Time · SCATT classic</option>
            <option value="speed">Movement speed</option>
            <option value="score">Score zone</option>
            <option value="group">Distance from group center</option>
          </select>
        </label>
        <label className="tool-select">
          Shots
          <select
            aria-label="Show shots"
            value={display.shot_scope}
            onChange={(event) =>
              setDisplay({ shot_scope: event.target.value as DisplayPreferences['shot_scope'] })
            }
          >
            <option value="none">None</option>
            <option value="last">Last shot</option>
            <option value="series">Series</option>
            <option value="all">All shots</option>
            <option value="selected">Selected shot</option>
          </select>
        </label>
        {display.shot_scope === 'series' && (
          <select
            aria-label="Series"
            value={series}
            onChange={(event) => setSeries(Number(event.target.value))}
          >
            <option value="0">Current series</option>
            {Array.from({ length: seriesCount }, (_, index) => (
              <option key={index} value={index + 1}>
                Series {index + 1}
              </option>
            ))}
          </select>
        )}
        {display.shot_scope === 'selected' && (
          <select
            aria-label="Selected shot"
            value={selectedNumber}
            onChange={(event) => setPickedShot(Number(event.target.value))}
          >
            {shots.map((shot) => (
              <option key={shot.number} value={shot.number}>
                Shot {shot.number}
              </option>
            ))}
          </select>
        )}
        <label title="Previous trace at 30% opacity">
          <input
            type="checkbox"
            checked={showGhost}
            onChange={(event) => {
              setShowGhost(event.target.checked);
              localStorage.setItem('oosst.v1.view.live.ghost', String(event.target.checked));
            }}
          />
          Ghost trace
        </label>
        <label title="Replay the trace one second after the follow-through">
          <input
            type="checkbox"
            checked={autoReplay}
            onChange={(event) => {
              setAutoReplay(event.target.checked);
              localStorage.setItem('oosst.v1.view.live.auto_replay', String(event.target.checked));
            }}
          />
          Auto replay
        </label>
        <label title="Average aiming point of the control window (cyan ×)">
          <input
            type="checkbox"
            checked={display.show_aap}
            onChange={(event) => setDisplay({ show_aap: event.target.checked })}
          />
          AAP
        </label>
        <label title="Session mean point of impact, the 10a0 centre (yellow +)">
          <input
            type="checkbox"
            checked={display.show_mpi}
            onChange={(event) => setDisplay({ show_mpi: event.target.checked })}
          />
          MPI
        </label>
        <details className="display-options">
          <summary>Display options</summary>
          <div className="display-options-grid">
            <label>
              Trace line width
              <input
                aria-label="Trace line width"
                type="range"
                min="0.5"
                max="12"
                step="0.1"
                value={display.line_width}
                onChange={(event) => setDisplay({ line_width: Number(event.target.value) })}
              />
              <output>{display.line_width.toFixed(1)} px</output>
            </label>
            <label title="Older parts of the trace are dropped; 0 keeps the whole trace">
              Max trace length (s)
              <input
                aria-label="Max trace length (s)"
                type="number"
                min="0"
                max="120"
                step="0.5"
                value={display.max_trace_s}
                onChange={(event) => {
                  const value = Number(event.target.value);
                  if (event.target.value !== '' && value >= 0 && value <= 120)
                    setDisplay({ max_trace_s: value });
                }}
              />
              <output>{display.max_trace_s > 0 ? `last ${display.max_trace_s} s` : 'whole trace'}</output>
            </label>
            <label>
              <input
                type="checkbox"
                checked={display.fade_colors}
                onChange={(event) => setDisplay({ fade_colors: event.target.checked })}
              />
              Fade between colors
            </label>
            {display.color_mode === 'speed' && (
              <label>
                Speed scale
                <select
                  aria-label="Speed scale"
                  value={display.speed_scale}
                  onChange={(event) =>
                    setDisplay({ speed_scale: event.target.value as DisplayPreferences['speed_scale'] })
                  }
                >
                  <option value="auto">Auto: fastest in this trace</option>
                  <option value="fixed">Fixed maximum</option>
                </select>
              </label>
            )}
            {display.color_mode === 'speed' && display.speed_scale === 'fixed' && (
              <label>
                Speed color maximum (rings/s)
                <input
                  aria-label="Speed color maximum (rings/s)"
                  type="number"
                  min="0.5"
                  max="100"
                  step="0.5"
                  value={display.speed_max_rings_s}
                  onChange={(event) => {
                    const value = Number(event.target.value);
                    if (value >= 0.5 && value <= 100) setDisplay({ speed_max_rings_s: value });
                  }}
                />
              </label>
            )}
            <label>
              <input
                type="checkbox"
                checked={display.show_scores}
                onChange={(event) => setDisplay({ show_scores: event.target.checked })}
              />
              Show scores on target
            </label>
            <label>
              <input
                type="checkbox"
                checked={display.show_rings}
                onChange={(event) => setDisplay({ show_rings: event.target.checked })}
              />
              Show scoring rings
            </label>
            <label>
              Canvas paper color
              <input
                aria-label="Canvas paper color"
                type="color"
                value={display.paper_color}
                onChange={(event) => setDisplay({ paper_color: event.target.value })}
              />
            </label>
            <div className="paper-swatches" role="group" aria-label="Paper color presets">
              {[
                ['Neutral', '#edece5'],
                ['Warm card', '#f4e7b5'],
                ['Yellow card', '#eed68c'],
                ['White', '#ffffff'],
              ].map(([label, color]) => (
                <button
                  key={color}
                  type="button"
                  title={label}
                  aria-label={`${label} paper`}
                  aria-pressed={display.paper_color === color}
                  style={{ backgroundColor: color }}
                  onClick={() => setDisplay({ paper_color: color })}
                />
              ))}
            </div>
          </div>
        </details>
      </div>
      <div className="legend trace-legend" aria-label="Trace color legend">
        {displayTrace?.gradient ? (
          <GradientBar gradient={displayTrace.gradient} />
        ) : (
          displayTrace?.legend.map((entry) => (
            <span key={entry.label}>
              <i style={{ backgroundColor: entry.color }} />
              {entry.label}
            </span>
          ))
        )}
        <span className="target-trace-status" role="status" aria-label="Trace state">
          {recorded
            ? trace
              ? 'RECORDED TRACE'
              : 'SHOT GROUP'
            : trace?.phase === 'outside_dwell'
              ? `OUTSIDE CANVAS ${(trace.outside_elapsed_us / 1_000_000).toFixed(1)} / ${(trace.outside_required_us / 1_000_000).toFixed(1)} s`
              : trace?.phase === 'waiting_for_exit'
                ? 'WAITING FOR CANVAS EXIT'
                : trace?.phase === 'waiting_for_return'
                  ? 'WAITING FOR RETURN'
                  : trace?.finished
                    ? 'TRACE HELD'
                    : 'LIVE TRACE'}
        </span>
      </div>
      <div className="target-stage" aria-label="Live target and aim trace">
        <canvas
          ref={canvasRef}
          className={correction ? 'target-canvas correcting' : 'target-canvas'}
          aria-label="Target with live aiming trace and shot markers"
          onDoubleClick={correction ? undefined : fitTarget}
          onPointerDown={(event) => {
            pointers.current.set(event.pointerId, { x: event.clientX, y: event.clientY });
            event.currentTarget.setPointerCapture(event.pointerId);
            correcting.current = Boolean(correction) && pointers.current.size === 1;
            if (correcting.current) correction?.onPoint(toTarget(event));
          }}
          onPointerMove={(event) => {
            const previous = pointers.current.get(event.pointerId);
            if (!previous) return;
            if (correcting.current && pointers.current.size === 1) {
              correction?.onPoint(toTarget(event));
              return;
            }
            correcting.current = false;
            const bounds = event.currentTarget.getBoundingClientRect();
            const other = [...pointers.current.entries()].find(([id]) => id !== event.pointerId)?.[1];
            if (other) {
              const before = Math.hypot(previous.x - other.x, previous.y - other.y);
              const after = Math.hypot(event.clientX - other.x, event.clientY - other.y);
              if (before > 0)
                changeZoom((zoomRef.current * after) / before, {
                  x: (((event.clientX + other.x) / 2 - bounds.left) * 800) / bounds.width - 400,
                  y: (((event.clientY + other.y) / 2 - bounds.top) * 800) / bounds.height - 400,
                });
            } else
              setPan((pan) => ({
                x: pan.x + ((event.clientX - previous.x) * 800) / bounds.width,
                y: pan.y + ((event.clientY - previous.y) * 800) / bounds.height,
              }));
            pointers.current.set(event.pointerId, { x: event.clientX, y: event.clientY });
          }}
          onPointerUp={(event) => {
            correcting.current = false;
            pointers.current.delete(event.pointerId);
            event.currentTarget.releasePointerCapture(event.pointerId);
          }}
          onPointerCancel={(event) => pointers.current.delete(event.pointerId)}
          data-trace-points={trace?.points ?? 0}
          data-trace-first-us={trace?.first_t_us ?? ''}
          data-trace-last-us={trace?.last_t_us ?? ''}
          data-trace-shot-us={trace?.shot_t_us ?? ''}
          data-trace-phase={trace?.phase ?? 'idle'}
          data-ghost-points={
            showGhost
              ? recorded && playhead !== null
                ? (trace?.points ?? 0)
                : (trace?.ghost_points ?? 0)
              : 0
          }
          data-visible-shots={
            playhead === null
              ? scopedShots.length
              : scopedShots.filter((shot) => shot.t_us <= playhead).length
          }
          data-shot-numbers={scopedShots.map((shot) => shot.number).join(',')}
          data-line-width={display.line_width}
          data-show-scores={display.show_scores}
          data-show-rings={display.show_rings}
          data-paper-color={display.paper_color}
          data-color-mode={display.color_mode}
          data-max-trace-s={display.max_trace_s}
          data-correction-x={correction?.point.x_mm ?? ''}
          data-correction-y={correction?.point.y_mm ?? ''}
          data-aap-x={live?.aap_x_mm ?? ''}
          data-aap-y={live?.aap_y_mm ?? ''}
          data-fade-colors={display.fade_colors}
          data-shot-scope={display.shot_scope}
          data-outside-required-us={trace?.outside_required_us ?? 0}
          data-outside-elapsed-us={trace?.outside_elapsed_us ?? 0}
          data-replay-us={playhead ?? ''}
          data-replay-active={playing}
          data-zoom={zoom}
          data-pan-x={pan.x}
          data-pan-y={pan.y}
          data-trace-colors={[...new Set(displayTrace?.segments.map((segment) => segment.color) ?? [])].join(
            ',',
          )}
        />
        <div className="target-axis target-axis-x">NOMINAL X / MM</div>
        <div className="target-axis target-axis-y">NOMINAL Y / MM</div>
      </div>
      <div className="target-tools target-tools-bottom" aria-label="Replay and zoom controls">
        <button
          className="button button-secondary icon-button"
          title={playing ? 'Pause replay' : 'Replay trace'}
          aria-label={playing ? 'Pause replay' : 'Replay trace'}
          disabled={!canReplay}
          onClick={() => {
            cancelAutoReplay();
            if (playing) setPlaying(false);
            else {
              if (playhead === null || playhead >= last) setPlayhead(first);
              setPlaying(true);
            }
          }}
        >
          {playing ? <Pause size={15} /> : <Play size={15} />}
        </button>
        <button
          className="button button-secondary icon-button"
          title="Show complete trace"
          aria-label="Show complete trace"
          disabled={playhead === null}
          onClick={() => {
            cancelAutoReplay();
            setPlaying(false);
            setPlayhead(null);
          }}
        >
          <RotateCcw size={15} />
        </button>
        <select
          aria-label="Replay speed"
          value={speed}
          onChange={(event) => {
            const next = Number(event.target.value);
            setSpeed(next);
            localStorage.setItem('oosst.v1.view.live.replay_speed', String(next));
          }}
        >
          {[0.25, 0.5, 1, 2, 4].map((speed) => (
            <option key={speed} value={speed}>
              {speed}x
            </option>
          ))}
        </select>
        <input
          className="replay-position"
          aria-label="Replay position"
          type="range"
          min="0"
          max={Math.max(1, last - first)}
          step="1000"
          value={(playhead ?? last) - first}
          disabled={!canReplay}
          onChange={(event) => {
            cancelAutoReplay();
            setPlaying(false);
            setPlayhead(first + Number(event.target.value));
          }}
        />
        <output>
          {((playhead ?? last) - first) / 1_000_000 < 0
            ? '0.0'
            : (((playhead ?? last) - first) / 1_000_000).toFixed(1)}{' '}
          / {((last - first) / 1_000_000).toFixed(1)} s
        </output>
        <span className="tool-spacer" />
        <button
          className="button button-secondary icon-button"
          title="Zoom out"
          aria-label="Zoom out"
          disabled={zoom <= 0.5}
          onClick={() => changeZoom(zoomRef.current / 1.25)}
        >
          <ZoomOut size={15} />
        </button>
        <input
          aria-label="Target zoom"
          className="target-zoom"
          type="range"
          min="0.5"
          max="8"
          step="0.25"
          value={zoom}
          onChange={(event) => changeZoom(Number(event.target.value))}
        />
        <output>{Math.round(zoom * 100)}%</output>
        <button
          className="button button-secondary icon-button"
          title="Zoom in"
          aria-label="Zoom in"
          disabled={zoom >= 8}
          onClick={() => changeZoom(zoomRef.current * 1.25)}
        >
          <ZoomIn size={15} />
        </button>
        <button
          className="button button-secondary icon-button"
          title="Fit target"
          aria-label="Fit target"
          onClick={fitTarget}
        >
          <Maximize size={15} />
        </button>
      </div>
    </div>
  );
}
