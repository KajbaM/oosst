import { memo } from 'react';
import { useDisplayPreferences, useTracePalette, type DisplayPreferences } from './displayPreferences';
import DraftNumber from './DraftNumber';
import { t } from './i18n';
import { boundsAt } from './settingsSchema';
import type { GroupOverlayKind, InterpolatedStyle } from './targetRenderer';
import {
  OVERLAYS,
  pauseBounds,
  speedPctBounds,
  useAutoReplayPause,
  useAutoReplaySpeed,
  useGroupOverlays,
  useInterpolatedStyle,
  useSmoothZoom,
} from './targetSettings';
import TraceColorEditor from './TraceColorEditor';
import { AdvancedChangedNotice, UiModeSwitch, useShowsSetting } from './uiMode';

const lineWidthBounds = boundsAt('display.trace_line_width_px');
const maxTraceBounds = boundsAt('display.max_trace_s');
const headingBounds = boundsAt('display.trace_heading_ms');
const speedBounds = boundsAt('display.speed_max_rings_per_s');
const OVERLAY_LABELS: Record<GroupOverlayKind, string> = {
  mpi: t('target.mpiCross'),
  enclosing_circle: t('target.enclosingCircle'),
  extreme_spread: t('target.extremeSpread'),
  r50: t('target.r50Circle'),
};

/**
 * The panel "Display options" of the target view (docs/13 §5.1). The target
 * view draws again with each frame of the trace; `memo` keeps this panel out
 * of that, because it reads all its values from the view settings.
 */
const DisplayOptions = memo(function DisplayOptions() {
  const [display, setDisplay] = useDisplayPreferences();
  const [palette] = useTracePalette();
  const [autoPauseMs, setAutoPauseMs] = useAutoReplayPause();
  const [autoSpeedPct, setAutoSpeedPct] = useAutoReplaySpeed();
  const [smoothZoom, setSmoothZoom] = useSmoothZoom();
  const [interpolated, setInterpolated] = useInterpolatedStyle();
  const [overlays, setOverlays] = useGroupOverlays();
  // FR-UI-008: the simple mode shows the basic settings only.
  const shows = useShowsSetting();
  return (
    <details
      className="display-options"
      onToggle={(event) => {
        // Keep the panel inside the viewport when the toolbar wraps.
        const summary = event.currentTarget.querySelector('summary')?.getBoundingClientRect();
        const panel = event.currentTarget.querySelector<HTMLElement>('.display-options-grid');
        if (!summary || !panel) return;
        const width = Math.min(640, window.innerWidth - 24);
        panel.style.position = 'fixed';
        panel.style.width = `${width}px`;
        panel.style.top = `${summary.bottom + 6}px`;
        panel.style.right = 'auto';
        panel.style.left = `${Math.max(12, Math.min(summary.right - width, window.innerWidth - width - 12))}px`;
        panel.style.maxHeight = `${Math.max(160, window.innerHeight - summary.bottom - 18)}px`;
      }}
    >
      <summary>{t('target.displayOptions')}</summary>
      <div className="display-options-grid">
        <div className="display-options-mode">
          <UiModeSwitch />
          <AdvancedChangedNotice />
        </div>
        {shows('display.trace_line_width_px') && (
          <label>
            {t('target.traceLineWidth')}
            <input
              aria-label={t('target.traceLineWidth')}
              data-setting-key="display.trace_line_width_px"
              type="range"
              min={lineWidthBounds.min}
              max={lineWidthBounds.max}
              step="0.1"
              value={display.line_width}
              onChange={(event) => setDisplay({ line_width: Number(event.target.value) })}
            />
            <output>{t('unit.pxValue', { value: display.line_width.toFixed(1) })}</output>
          </label>
        )}
        {shows('display.max_trace_s') && (
          <label title={t('target.olderPartsTraceDropped')}>
            {t('target.maxTraceLengthS')}
            <DraftNumber
              aria-label={t('target.maxTraceLengthS')}
              min={maxTraceBounds.min}
              max={maxTraceBounds.max}
              step="0.5"
              value={display.max_trace_s}
              data-setting-key="display.max_trace_s"
              live
              onCommit={(value) => setDisplay({ max_trace_s: value })}
            />
            <output>
              {display.max_trace_s > 0
                ? t('target.lastSeconds', { max_trace_s: display.max_trace_s })
                : t('target.wholeTrace')}
            </output>
          </label>
        )}
        {shows('display.show_interpolated') && (
          <label title={t('target.segmentsOverMissingSamples')}>
            {t('target.interpolatedPieces')}
            <select
              aria-label={t('target.interpolatedPieces')}
              data-setting-key="display.show_interpolated"
              value={interpolated}
              onChange={(event) => setInterpolated(event.target.value as InterpolatedStyle)}
            >
              <option value="dashed">{t('target.dashed')}</option>
              <option value="solid">{t('target.solid')}</option>
              <option value="hidden">{t('target.hidden')}</option>
            </select>
          </label>
        )}
        {shows('live.auto_replay.pause_ms') && (
          <label>
            {t('target.autoReplayPauseMs')}
            <DraftNumber
              aria-label={t('target.autoReplayPauseMs')}
              data-setting-key="live.auto_replay.pause_ms"
              min={pauseBounds.min}
              max={pauseBounds.max}
              step="100"
              value={autoPauseMs}
              live
              onCommit={setAutoPauseMs}
            />
          </label>
        )}
        {shows('live.auto_replay.speed_pct') && (
          <label>
            {t('target.autoReplayRate')}
            <DraftNumber
              aria-label={t('target.autoReplayRate')}
              data-setting-key="live.auto_replay.speed_pct"
              min={speedPctBounds.min}
              max={speedPctBounds.max}
              step="10"
              value={autoSpeedPct}
              live
              onCommit={setAutoSpeedPct}
            />
          </label>
        )}
        {shows('display.group_overlay') && (
          <fieldset className="overlay-choices">
            <legend>{t('target.groupOverlay')}</legend>
            {OVERLAYS.map((overlay) => (
              <label key={overlay}>
                <input
                  type="checkbox"
                  data-setting-key="display.group_overlay"
                  checked={overlays.includes(overlay)}
                  onChange={(event) =>
                    setOverlays(
                      event.target.checked
                        ? [...overlays, overlay]
                        : overlays.filter((item) => item !== overlay),
                    )
                  }
                />
                {OVERLAY_LABELS[overlay]}
              </label>
            ))}
          </fieldset>
        )}
        {shows('display.fade_colors') && (
          <label>
            <input
              type="checkbox"
              checked={display.fade_colors}
              data-setting-key="display.fade_colors"
              onChange={(event) => setDisplay({ fade_colors: event.target.checked })}
            />
            {t('target.fadeBetweenColors')}
          </label>
        )}
        {shows('display.palette') && (
          <label title={t('target.paletteTitle')}>
            {t('target.palette')}
            <select
              aria-label={t('target.palette')}
              data-setting-key="display.palette"
              value={display.palette}
              onChange={(event) =>
                setDisplay({ palette: event.target.value as DisplayPreferences['palette'] })
              }
            >
              <option value="default">{t('target.paletteDefault')}</option>
              <option value="cvd_safe">{t('target.paletteCvd')}</option>
            </select>
          </label>
        )}
        {shows('display.smoothing') && (
          <label title={t('target.smoothingTitle')}>
            <input
              type="checkbox"
              data-setting-key="display.smoothing"
              checked={display.smoothing === 'one_euro'}
              onChange={(event) => setDisplay({ smoothing: event.target.checked ? 'one_euro' : 'off' })}
            />
            {t('target.smoothing')}
          </label>
        )}
        {shows('display.on_target_glow') && (
          <label title={t('target.glowTitle')}>
            <input
              type="checkbox"
              data-setting-key="display.on_target_glow"
              checked={display.on_target_glow}
              onChange={(event) => setDisplay({ on_target_glow: event.target.checked })}
            />
            {t('target.glow')}
          </label>
        )}
        {shows('display.shot_marker') && (
          <label title={t('target.shotMarkerTitle')}>
            {t('target.shotMarker')}
            <select
              data-setting-key="display.shot_marker"
              value={display.shot_marker}
              onChange={(event) =>
                setDisplay({
                  shot_marker: event.target.value === 'fixed_px' ? 'fixed_px' : 'true_calibre',
                })
              }
            >
              <option value="true_calibre">{t('target.shotMarkerCalibre')}</option>
              <option value="fixed_px">{t('target.shotMarkerFixed')}</option>
            </select>
          </label>
        )}
        {shows('display.trace_heading_ms') && (
          <label title={t('target.traceHeadingTitle')}>
            {t('target.traceHeading')}
            <DraftNumber
              className="numeric-control"
              data-setting-key="display.trace_heading_ms"
              min={headingBounds.min}
              max={headingBounds.max}
              step={10}
              value={display.trace_heading_ms}
              live
              onCommit={(value) => setDisplay({ trace_heading_ms: Math.round(value) })}
            />
          </label>
        )}
        {shows('display.trace_colors') &&
          display.color_mode === 'time' &&
          palette === 'custom' &&
          display.trace_colors && (
            <TraceColorEditor
              value={display.trace_colors}
              cvd={display.palette === 'cvd_safe'}
              onChange={(next) => setDisplay({ trace_colors: next })}
            />
          )}
        {shows('display.smooth_zoom') && (
          <label title={t('target.smoothZoomTitle')}>
            <input
              type="checkbox"
              data-setting-key="display.smooth_zoom"
              checked={smoothZoom}
              onChange={(event) => setSmoothZoom(event.target.checked)}
            />
            {t('target.smoothZoom')}
          </label>
        )}
        {shows('display.speed_scale') && display.color_mode === 'speed' && (
          <label>
            {t('target.speedScale')}
            <select
              aria-label={t('target.speedScale')}
              value={display.speed_scale}
              data-setting-key="display.speed_scale"
              onChange={(event) =>
                setDisplay({ speed_scale: event.target.value as DisplayPreferences['speed_scale'] })
              }
            >
              <option value="auto">{t('target.autoFastestTrace')}</option>
              <option value="fixed">{t('target.fixedMaximum')}</option>
            </select>
          </label>
        )}
        {shows('display.speed_max_rings_per_s') &&
          display.color_mode === 'speed' &&
          display.speed_scale === 'fixed' && (
            <label>
              {t('target.speedColorMaximumRings')}
              <DraftNumber
                aria-label={t('target.speedColorMaximumRings')}
                data-setting-key="display.speed_max_rings_per_s"
                min={speedBounds.min}
                max={speedBounds.max}
                step="0.5"
                value={display.speed_max_rings_s}
                live
                onCommit={(value) => setDisplay({ speed_max_rings_s: value })}
              />
            </label>
          )}
        {shows('display.show_scores') && (
          <label>
            <input
              type="checkbox"
              checked={display.show_scores}
              data-setting-key="display.show_scores"
              onChange={(event) => setDisplay({ show_scores: event.target.checked })}
            />
            {t('target.showScoresTarget')}
          </label>
        )}
        {shows('display.show_rings') && (
          <label>
            <input
              type="checkbox"
              checked={display.show_rings}
              data-setting-key="display.show_rings"
              onChange={(event) => setDisplay({ show_rings: event.target.checked })}
            />
            {t('target.showScoringRings')}
          </label>
        )}
        {shows('display.show_inner_ten') && (
          <label>
            <input
              type="checkbox"
              checked={display.show_inner_ten}
              data-setting-key="display.show_inner_ten"
              onChange={(event) => setDisplay({ show_inner_ten: event.target.checked })}
            />
            {t('target.showInnerTen')}
          </label>
        )}
        {shows('display.show_ring_numbers') && (
          <label>
            <input
              type="checkbox"
              checked={display.show_ring_numbers}
              data-setting-key="display.show_ring_numbers"
              onChange={(event) => setDisplay({ show_ring_numbers: event.target.checked })}
            />
            {t('target.showRingNumbers')}
          </label>
        )}
        {shows('display.paper_color') && (
          <label>
            {t('target.canvasPaperColor')}
            <input
              aria-label={t('target.canvasPaperColor')}
              type="color"
              value={display.paper_color}
              data-setting-key="display.paper_color"
              onChange={(event) => setDisplay({ paper_color: event.target.value })}
            />
          </label>
        )}
        {shows('display.paper_color') && (
          <div className="paper-swatches" role="group" aria-label={t('target.paperColorPresets')}>
            {[
              [t('target.neutral'), '#edece5'],
              [t('target.warmCard'), '#f4e7b5'],
              [t('target.yellowCard'), '#eed68c'],
              [t('target.white'), '#ffffff'],
            ].map(([label, color]) => (
              <button
                key={color}
                type="button"
                title={label}
                aria-label={t('target.paperLabel', { label })}
                aria-pressed={display.paper_color === color}
                style={{ backgroundColor: color }}
                onClick={() => setDisplay({ paper_color: color })}
              />
            ))}
          </div>
        )}
      </div>
    </details>
  );
});

export default DisplayOptions;
