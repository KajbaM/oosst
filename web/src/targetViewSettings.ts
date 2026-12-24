import type { DisplayPreferences } from './displayPreferences';

/**
 * The settings keys of the target toolbars and of the "Display options"
 * panel (FR-UI-008, docs/13 §5.1). The simple mode shows the keys that the
 * schema marks `basic`; the levels come from the schema (A3).
 */
export const TARGET_VIEW_SETTING_KEYS = [
  'display.color_mode',
  'display.trace_color_preset',
  'display.show_shots',
  'display.ghost_previous',
  'live.auto_replay.enabled',
  'display.show_aap',
  'display.trace_line_width_px',
  'display.max_trace_s',
  'display.show_interpolated',
  'live.auto_replay.pause_ms',
  'live.auto_replay.speed_pct',
  'display.group_overlay',
  'display.fade_colors',
  'display.palette',
  'display.smoothing',
  'display.on_target_glow',
  'display.shot_marker',
  'display.trace_heading_ms',
  'display.trace_colors',
  'display.smooth_zoom',
  'display.speed_scale',
  'display.speed_max_rings_per_s',
  'display.show_scores',
  'display.show_rings',
  'display.show_inner_ten',
  'display.show_ring_numbers',
  'display.paper_color',
  'display.zoom',
  'live.replay_loop.before_ms',
  'live.replay_loop.after_ms',
] as const;

/** The values of the target view that are kept in more than one store. */
export interface TargetViewValues {
  display: DisplayPreferences;
  palette: 'oosst' | 'custom';
  ghost: boolean;
  interpolated: string;
  /** The group overlays in the order of the schema enum. */
  overlays: readonly string[];
  smoothZoom: boolean;
  autoPauseMs: number;
  autoSpeedPct: number;
  loopWindow: { before_ms: number; after_ms: number };
}

/**
 * The values of the target view as a settings document, for the count
 * "Advanced settings changed: N" (FR-UI-008). A control that shows only in
 * one colour mode counts only in that mode, as the advanced mode shows it
 * only then. A key without a value here is not counted.
 */
export function targetViewSettings(values: TargetViewValues): unknown {
  const { display } = values;
  const speed = display.color_mode === 'speed';
  return {
    display: {
      ghost_previous: values.ghost,
      show_aap: display.show_aap,
      trace_line_width_px: display.line_width,
      show_interpolated: values.interpolated,
      group_overlay: values.overlays,
      fade_colors: display.fade_colors,
      palette: display.palette,
      smoothing: display.smoothing,
      on_target_glow: display.on_target_glow,
      trace_heading_ms: display.trace_heading_ms,
      trace_colors:
        display.color_mode === 'time' && values.palette === 'custom' ? display.trace_colors : undefined,
      smooth_zoom: values.smoothZoom,
      speed_scale: speed ? display.speed_scale : undefined,
      speed_max_rings_per_s: speed && display.speed_scale === 'fixed' ? display.speed_max_rings_s : undefined,
      paper_color: display.paper_color,
    },
    live: {
      auto_replay: { pause_ms: values.autoPauseMs, speed_pct: values.autoSpeedPct },
      replay_loop: values.loopWindow,
    },
  };
}
