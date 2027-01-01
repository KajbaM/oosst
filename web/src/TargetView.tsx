import { useCanvasRevision } from './canvasRestore';
import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import type { OverlayTrace } from './traceOverlay';
import DisplayOptions from './DisplayOptions';
import { Maximize, ZoomIn, ZoomOut } from 'lucide-react';
import { group_summary_json, preset_trace_colors_json } from '../pkg/oosst_wasm';
import {
  nextColorChoice,
  useDisplayPreferences,
  useTracePalette,
  type ColorChoice,
  type DisplayPreferences,
} from './displayPreferences';
import ReplayTransport from './ReplayTransport';
import { t } from './i18n';
import { useScoreMode } from './scoreMode';
import { defaultAt } from './settingsSchema';
import { useShortcutAction, type ShortcutAction } from './shortcuts';
import {
  seriesShots,
  seriesTitle,
  sessionStatistics,
  shotLabel,
  statisticsShots,
  type Phases,
} from './shotNumbers';
import { type GroupGeometry, type ViewGeometry } from './targetRenderer';
import { TargetScene, type Correction, type SceneTrace } from './targetScene';
import { OVERLAYS, useGhostTrace, useGroupOverlays, useInterpolatedStyle } from './targetSettings';
import type { LiveMetrics, Shot, Target, TraceRender } from './types';
import { boolCodec, useViewSetting } from './viewSettings';
import { TARGET_VIEW_SETTING_KEYS, targetViewSettings } from './targetViewSettings';
import { HiddenSettingsGroup, useHiddenSettings } from './uiMode';
import TraceLegend from './TraceLegend';
import { useTargetPointer } from './useTargetPointer';
import { FIT_LABELS, useTargetZoom } from './useTargetZoom';
import { useTraceReplay, type SeekRef } from './useTraceReplay';
import { FIT_MODES, nextFitMode, ZOOM_MAX, ZOOM_MIN, type FitMode } from './zoom';

interface Props {
  target: Target | null;
  /**
   * The state of the trace. A new object tells that the trace changed. A
   * recorded trace has its segments too, for the ghost and the brush.
   */
  trace: SceneTrace | null;
  shots: Shot[];
  /** The phases of the session summary, for the phase number of a series. */
  phases?: Phases;
  recorded?: boolean;
  /** The next shot is a sighter, or the selected shot was one (FR-LIVE-010). */
  sighter?: boolean;
  selectedShotNumber?: number | null;
  /** Draws the trace with the display settings. Keep the function while the target stays. */
  renderStyled: (
    settings: DisplayPreferences,
    at: number | null,
    centerX: number,
    centerY: number,
  ) => TraceRender | null;
  seekRef?: SeekRef;
  /** Called with the replay playhead time (µs) or `null` (FR-REP-003). */
  onPlayheadChange?: (t_us: number | null) => void;
  /** Overlay traces in place of the single trace (FR-REP-004, FR-PAR-004). */
  traceOverlays?: OverlayTrace[] | null;
  /** A brushed time window to highlight on the trace (FR-MET-010). */
  brush?: { from_us: number; to_us: number } | null;
  /** Control-window metrics: draws the average aiming point (AAP) cross. */
  live?: LiveMetrics | null;
  /** Shot placement correction mode. */
  correction?: Correction | null;
  /** Sample times of the trace (µs) for the ±1 sample replay steps. */
  sampleTimes?: () => number[];
  /** Controls next to the replay transport (History shot navigation). */
  replayNavigation?: ReactNode;
  /** Start the replay when the trace is loaded (FR-REP-002: keep the replay mode). */
  autoPlay?: boolean;
  /** Reports the replay state, so the next shot can keep it. */
  onPlayingChange?: (playing: boolean) => void;
}

const groupGeometry = (shots: Shot[]) =>
  JSON.parse(group_summary_json(JSON.stringify(shots))) as GroupGeometry;

// Control time C (`metrics.control_time_ms`) for a trace that has none yet.
const controlDefaultUs = defaultAt<number>('metrics.control_time_ms') * 1000;

/**
 * The target view with its toolbars. The group counts the hidden settings
 * of the toolbars and of the Display options panel (FR-UI-008).
 */
export default function TargetView(props: Props) {
  return (
    <HiddenSettingsGroup>
      <TargetViewContent {...props} />
    </HiddenSettingsGroup>
  );
}

function TargetViewContent({
  target,
  trace,
  shots,
  phases,
  recorded = false,
  sighter = false,
  selectedShotNumber,
  renderStyled,
  seekRef,
  onPlayheadChange,
  brush = null,
  traceOverlays = null,
  live,
  correction,
  sampleTimes,
  replayNavigation,
  autoPlay = false,
  onPlayingChange,
}: Props) {
  // Drawing transform of the last frame, for canvas → target mm conversion.
  const geometry = useRef<ViewGeometry>({ centerX: 400, centerY: 400, scale: 1 });
  const [display, setDisplay] = useDisplayPreferences();
  const [palette, setPalette] = useTracePalette();
  const [canvasSize, setCanvasSize] = useState(520);
  const [pickedSeries, setSeries] = useState(0);
  const [chosenShot, setPickedShot] = useState(0);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const revision = useCanvasRevision();
  // The definition, not only the id: an edited custom target keeps its id.
  const faceDefinition = useMemo(() => JSON.stringify(target), [target]);
  const scene = useRef<TargetScene | null>(null);
  const [scoreMode] = useScoreMode();
  const [showGhost, setShowGhost] = useGhostTrace();
  const [interpolated] = useInterpolatedStyle();
  const [overlays] = useGroupOverlays();
  const [groupOn, setGroupOn] = useViewSetting('live', 'group_overlay_on', boolCodec, false);
  const replay = useTraceReplay({
    trace,
    targetId: target?.id,
    autoPlay,
    sampleTimes,
    seekRef,
    onPlayheadChange,
    onPlayingChange,
  });
  const { playhead, playing, first, last, shotUs, seek } = replay;
  // An undo can remove the selected shot or series: then the newest one shows again.
  const pickedShot = shots.some((shot) => shot.number === chosenShot) ? chosenShot : 0;
  const selectedNumber = pickedShot || selectedShotNumber || shots.at(-1)?.number || 1;
  // Series come from the core (session actor `series_index`, FR-SES-007).
  const statistics = useMemo(() => sessionStatistics(shots), [shots]);
  const groups = useMemo(() => seriesShots(shots, statistics), [shots, statistics]);
  const series = statistics.series.some((item) => item.number === pickedSeries) ? pickedSeries : 0;
  const currentSeries =
    series ||
    statistics.trend.points.find((point) => point.number === selectedNumber)?.series ||
    statistics.trend.points.at(-1)?.series ||
    1;
  const scopedShots = useMemo(() => {
    if (display.shot_scope === 'series') return groups[currentSeries - 1] ?? [];
    return shots.filter(
      (shot) =>
        display.shot_scope === 'session' ||
        (display.shot_scope === 'last' && shot.number === shots.at(-1)?.number) ||
        (display.shot_scope === 'selected' && shot.number === selectedNumber),
    );
  }, [shots, groups, display.shot_scope, selectedNumber, currentSeries]);
  // Group colouring uses the shown group; with markers hidden, the session.
  // Only shots that count in the statistics make a group (FR-SES-005).
  const groupShots = useMemo(
    () => statisticsShots(display.shot_scope === 'none' ? shots : scopedShots),
    [scopedShots, shots, display.shot_scope],
  );
  const group = useMemo(() => groupGeometry(groupShots), [groupShots]);
  // The MPI cross is the session MPI: the absolute-ten centre of 10a0.
  const sessionGroup = useMemo(() => groupGeometry(statisticsShots(shots)), [shots]);
  // The custom intervals apply only while the custom preset is on (FR-PAR-002).
  const styleSettings = useMemo(
    () => ({ ...display, trace_colors: palette === 'custom' ? display.trace_colors : null }),
    [display, palette],
  );
  const groupX = group.mpi_x_mm ?? 0;
  const groupY = group.mpi_y_mm ?? 0;
  const displayTrace = useMemo(
    () => (trace ? renderStyled(styleSettings, playhead, groupX, groupY) : null),
    [trace, renderStyled, styleSettings, playhead, groupX, groupY],
  );
  // The brushed window of a recorded trace (FR-MET-010).
  const brushed = useMemo(
    () => (brush && trace?.segments?.startingIn(brush.from_us, brush.to_us)) || null,
    [brush, trace],
  );
  const view = useTargetZoom({ target, canvasRef, segments: displayTrace?.segments });
  const { zoom, shown, pan, manual, fitMode, changeZoom, fitTarget, chooseFit, zoomToRing } = view;
  const colorChoice: ColorChoice = display.color_mode === 'time' ? palette : display.color_mode;
  const overlaySet = useMemo(() => new Set(overlays), [overlays]);
  // FR-UI-008: the simple mode shows the basic settings only. A hidden
  // setting still applies; one that is not the default counts.
  const shows = useHiddenSettings(
    TARGET_VIEW_SETTING_KEYS,
    targetViewSettings({
      display,
      palette,
      ghost: showGhost,
      interpolated,
      overlays: OVERLAYS.filter((overlay) => overlaySet.has(overlay)),
      smoothZoom: view.smoothZoom,
      autoPauseMs: replay.autoPauseMs,
      autoSpeedPct: replay.autoSpeedPct,
      loopWindow: replay.loopWindow,
    }),
  );

  useShortcutAction((action: ShortcutAction) => {
    if (action.startsWith('zoom_ring_')) zoomToRing(Number(action.slice('zoom_ring_'.length)));
    else if (action === 'zoom_cycle') chooseFit(nextFitMode(fitMode));
    else if (action === 'fit') fitTarget();
    else if (action === 'replay') replay.togglePlay();
    else if (action === 'step_back') replay.stepSample(-1);
    else if (action === 'step_forward') replay.stepSample(1);
    else if (action === 'back_100') seek((playhead ?? last) - 100_000);
    else if (action === 'forward_100') seek((playhead ?? last) + 100_000);
    else if (action === 'jump_shot' && shotUs !== null) seek(shotUs);
    else if (action === 'loop_toggle') replay.setLoop(!replay.loop);
    else if (action === 'group_toggle') setGroupOn(!groupOn);
    else if (action === 'scope_toggle')
      setDisplay({ shot_scope: display.shot_scope === 'series' ? 'session' : 'series' });
    else if (action === 'color_cycle') {
      const next = nextColorChoice(colorChoice, display.trace_colors !== null);
      if (next === 'oosst' || next === 'custom') {
        setPalette(next);
        setDisplay({ color_mode: 'time' });
      } else setDisplay({ color_mode: next });
    }
  });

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
    const canvas = canvasRef.current;
    if (!canvas || !target) return;
    scene.current ??= new TargetScene();
    geometry.current = scene.current.draw(canvas, {
      target,
      faceDefinition,
      revision,
      canvasSize,
      zoom: shown.zoom,
      panX: shown.pan.x,
      panY: shown.pan.y,
      display,
      scoreMode,
      interpolated,
      sighter,
      recorded,
      showGhost,
      playhead,
      trace,
      displayTrace,
      traceOverlays,
      brushed,
      shots,
      scopedShots,
      groupOn,
      group,
      groupShots,
      sessionGroup,
      overlaySet,
      live,
      correction,
    });
  }, [
    canvasSize,
    scoreMode,
    correction,
    sighter,
    faceDefinition,
    live,
    sessionGroup,
    group,
    groupShots,
    groupOn,
    overlaySet,
    displayTrace,
    shots,
    scopedShots,
    target,
    shown.zoom,
    shown.pan.x,
    shown.pan.y,
    showGhost,
    recorded,
    playhead,
    trace,
    display,
    interpolated,
    brushed,
    traceOverlays,
    revision,
  ]);

  const pointer = useTargetPointer({ view, target, correction, geometry });
  const interpolatedCount = displayTrace?.segments.interpolatedCount ?? 0;
  return (
    <div className="target-view">
      <div className="target-tools target-tools-top" aria-label={t('target.targetViewControls')}>
        {(shows('display.color_mode') || shows('display.trace_color_preset')) && (
          <label className="tool-select">
            {t('target.traceColors')}
            <select
              data-setting-key="display.color_mode display.trace_color_preset"
              aria-label={t('target.traceColors')}
              value={colorChoice}
              onChange={(event) => {
                const value = event.target.value;
                if (value === 'oosst' || value === 'custom') {
                  setPalette(value);
                  // A new custom preset starts from the OOSST default intervals.
                  const seed =
                    value === 'custom' && !display.trace_colors
                      ? (JSON.parse(
                          preset_trace_colors_json(
                            Math.round((trace?.control_us ?? controlDefaultUs) / 1000),
                          ),
                        ) as DisplayPreferences['trace_colors'])
                      : display.trace_colors;
                  setDisplay({ color_mode: 'time', trace_colors: seed });
                } else setDisplay({ color_mode: value as DisplayPreferences['color_mode'] });
              }}
            >
              <option value="oosst">{t('target.timeOosst')}</option>
              <option value="custom">{t('target.traceColorsCustom')}</option>
              <option value="speed">{t('target.movementSpeed')}</option>
              <option value="score">{t('target.scoreZone')}</option>
              <option value="group">{t('target.distanceGroupCenter')}</option>
            </select>
          </label>
        )}
        {shows('display.show_shots') && (
          <label className="tool-select">
            {t('target.shots')}
            <select
              data-setting-key="display.show_shots"
              aria-label={t('target.showShots')}
              value={display.shot_scope}
              onChange={(event) =>
                setDisplay({ shot_scope: event.target.value as DisplayPreferences['shot_scope'] })
              }
            >
              <option value="none">{t('target.none')}</option>
              <option value="last">{t('target.lastShot')}</option>
              <option value="series">{t('target.series')}</option>
              <option value="session">{t('target.allShots')}</option>
              <option value="selected">{t('target.selectedShot')}</option>
            </select>
          </label>
        )}
        {display.shot_scope === 'series' && (
          <select
            aria-label={t('target.series')}
            value={series}
            onChange={(event) => setSeries(Number(event.target.value))}
          >
            <option value="0">{t('target.currentSeries')}</option>
            {statistics.series.map((item) => (
              <option key={item.number} value={item.number}>
                {seriesTitle(item, statistics.series, phases, false)}
              </option>
            ))}
          </select>
        )}
        {display.shot_scope === 'selected' && (
          <select
            aria-label={t('target.selectedShot')}
            value={selectedNumber}
            onChange={(event) => setPickedShot(Number(event.target.value))}
          >
            {shots.map((shot) => (
              <option key={shot.number} value={shot.number}>
                {t('target.shot', { shotLabel: shotLabel(shot, false) })}
              </option>
            ))}
          </select>
        )}
        {shows('display.ghost_previous') && (
          <label title={t('target.previousTrace30Opacity')}>
            <input
              type="checkbox"
              data-setting-key="display.ghost_previous"
              checked={showGhost}
              onChange={(event) => setShowGhost(event.target.checked)}
            />
            {t('target.ghostTrace')}
          </label>
        )}
        {shows('live.auto_replay.enabled') && (
          <label title={t('target.replayTraceAfterFollow')}>
            <input
              type="checkbox"
              data-setting-key="live.auto_replay.enabled"
              checked={replay.autoReplay}
              onChange={(event) => replay.setAutoReplay(event.target.checked)}
            />
            {t('target.autoReplay')}
          </label>
        )}
        {shows('display.show_aap') && (
          <label title={t('target.averageAimingPointControl')}>
            <input
              type="checkbox"
              checked={display.show_aap}
              data-setting-key="display.show_aap"
              onChange={(event) => setDisplay({ show_aap: event.target.checked })}
            />
            {t('target.aap')}
          </label>
        )}
        <label title={t('target.sessionMeanPointImpact')}>
          <input
            type="checkbox"
            checked={display.show_mpi}
            onChange={(event) => setDisplay({ show_mpi: event.target.checked })}
          />
          {t('target.mpi')}
        </label>
        <label title={t('target.groupOverlayShownShots')}>
          <input type="checkbox" checked={groupOn} onChange={(event) => setGroupOn(event.target.checked)} />
          {t('target.group')}
        </label>
        <DisplayOptions />
      </div>
      <TraceLegend trace={trace} styled={displayTrace} recorded={recorded} />
      <div className="target-stage" aria-label={t('target.liveTargetAimTrace')}>
        <canvas
          ref={canvasRef}
          className={correction ? 'target-canvas correcting' : 'target-canvas'}
          aria-label={t(sighter ? 'target.targetLiveAimingTraceSighter' : 'target.targetLiveAimingTrace')}
          data-sighter={sighter}
          {...pointer.handlers}
          data-target-id={target?.id ?? ''}
          data-trace-points={trace?.points ?? 0}
          data-overlay-traces={traceOverlays?.length ?? 0}
          data-brush-segments={brushed?.length ?? 0}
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
          data-show-inner-ten={display.show_inner_ten}
          data-show-ring-numbers={display.show_ring_numbers}
          data-paper-color={display.paper_color}
          data-color-mode={display.color_mode}
          data-max-trace-s={display.max_trace_s}
          data-correction-x={correction?.point.x_mm ?? ''}
          data-correction-y={correction?.point.y_mm ?? ''}
          data-aap-x={live?.aap_x_mm ?? ''}
          data-aap-y={live?.aap_y_mm ?? ''}
          data-fade-colors={display.fade_colors}
          data-palette={display.palette}
          data-smoothing={display.smoothing}
          data-shot-marker={display.shot_marker}
          data-trace-heading-ms={display.trace_heading_ms}
          data-on-target={displayTrace?.on_target ?? false}
          data-shot-scope={display.shot_scope}
          data-outside-required-us={trace?.outside_required_us ?? 0}
          data-outside-elapsed-us={trace?.outside_elapsed_us ?? 0}
          data-replay-us={playhead ?? ''}
          data-replay-active={playing}
          data-replay-auto={replay.autoPlaying}
          data-replay-speed={replay.playSpeed}
          data-replay-loop={replay.loopActive}
          data-zoom={Number(zoom.toFixed(4))}
          data-zoom-shown={Number(shown.zoom.toFixed(4))}
          data-zoom-mode={manual ? 'manual' : fitMode}
          data-pan-x={pan.x}
          data-pan-y={pan.y}
          data-group-shots={groupShots.map((shot) => shot.number).join(',')}
          data-group-overlay={groupOn ? [...overlays].sort().join(',') : ''}
          data-interpolated-segments={interpolatedCount}
          data-interpolated-style={interpolated}
          data-trace-colors={displayTrace?.segments.usedColors.join(',') ?? ''}
        />
        {pointer.band && <div className="rubber-band" aria-hidden="true" style={pointer.band} />}
        <div className="target-axis target-axis-x">{t('target.nominalXMm')}</div>
        <div className="target-axis target-axis-y">{t('target.nominalYMm')}</div>
      </div>
      <div className="target-tools target-tools-bottom" aria-label={t('target.replayZoomControls')}>
        <ReplayTransport
          canReplay={replay.canReplay}
          playing={playing}
          playhead={playhead}
          first={first}
          last={last}
          shotUs={shotUs}
          speed={replay.speed}
          loop={replay.loop}
          loopWindow={replay.loopWindow}
          loopWindowShown={shows('live.replay_loop.before_ms') || shows('live.replay_loop.after_ms')}
          onPlayPause={replay.togglePlay}
          onShowComplete={() => replay.stopAt(null)}
          onSeek={seek}
          onStepSample={replay.stepSample}
          onStepTime={(delta) => seek((playhead ?? last) + delta)}
          onJumpShot={() => shotUs !== null && seek(shotUs)}
          onSpeed={replay.setSpeed}
          onLoop={replay.setLoop}
          onLoopWindow={replay.setLoopWindow}
        />
        {replayNavigation}
        <span className="tool-spacer" />
        {shows('display.zoom') && (
          <select
            aria-label={t('target.zoomMode')}
            data-setting-key="display.zoom"
            value={manual ? 'manual' : fitMode}
            onChange={(event) => chooseFit(event.target.value as FitMode)}
          >
            {manual && (
              <option value="manual" disabled>
                {t('target.zoomManual', { percent: Math.round(zoom * 100) })}
              </option>
            )}
            {FIT_MODES.map((mode) => (
              <option key={mode} value={mode}>
                {FIT_LABELS[mode]}
              </option>
            ))}
          </select>
        )}
        <span className="zoom-buttons">
          <button
            className="button button-secondary icon-button"
            title={t('target.zoomOut')}
            aria-label={t('target.zoomOut')}
            disabled={zoom <= ZOOM_MIN}
            onClick={() => view.stepZoom(1 / 1.25)}
          >
            <ZoomOut size={15} />
          </button>
          <input
            aria-label={t('target.targetZoom')}
            className="target-zoom"
            type="range"
            min={ZOOM_MIN}
            max={ZOOM_MAX}
            step="0.25"
            value={zoom}
            onChange={(event) => changeZoom(Number(event.target.value), undefined, undefined, true)}
          />
          <output>{Math.round(zoom * 100)}%</output>
          <button
            className="button button-secondary icon-button"
            title={t('target.zoom')}
            aria-label={t('target.zoom')}
            disabled={zoom >= ZOOM_MAX}
            onClick={() => view.stepZoom(1.25)}
          >
            <ZoomIn size={15} />
          </button>
          <button
            className="button button-secondary icon-button"
            title={t('target.fitTarget')}
            aria-label={t('target.fitTarget')}
            onClick={fitTarget}
          >
            <Maximize size={15} />
          </button>
        </span>
      </div>
    </div>
  );
}
