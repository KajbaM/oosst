export interface Target {
  id: string;
  name: string;
  rings: { score: number; diameter_mm: number }[];
  black: { diameter_mm: number };
  inner_ten: { reference_diameter_mm: number };
  card: { width_mm: number; height_mm: number };
  default_projectile_diameter_mm: number;
}

export interface Shot {
  episode_start_us?: number;
  timing_approx?: boolean;
  t_us: number;
  number: number;
  x_mm: number;
  y_mm: number;
  score_int: number;
  score_tenths: number;
  inner_ten: boolean;
}

export interface Snapshot {
  session_id: string | null;
  status: 'idle' | 'created' | 'running' | 'paused' | 'ended' | 'recovered';
  title: string;
  target_id: string;
  input_mode: 'simulator' | 'camera';
  elapsed_us: number;
  shots: Shot[];
  zero_x_mm?: number;
  zero_y_mm?: number;
  corrections?: CorrectionRecord[];
}

/** An applied shot placement correction (FR-CAL-011/014 audit entry). */
export interface CorrectionRecord {
  shot_number: number;
  scope: 'from_shot' | 'series' | 'session' | 'from_now';
  dx_mm: number;
  dy_mm: number;
  from_us: number | null;
  first_shot: number;
  applied_us: number;
}

export interface AimPoint {
  x_mm: number;
  y_mm: number;
}

export interface TracePoint extends AimPoint {
  t_us: number;
  seq: number;
  break_before: boolean;
}

export interface TraceSegment {
  from: TracePoint;
  to: TracePoint;
  color: string;
  end_color?: string;
  /** Bridges missing samples (docs/08 §6.3): drawn dashed. */
  interpolated?: boolean;
}

export interface TraceRender {
  outside_elapsed_us: number;
  outside_required_us: number;
  canvas_half_width_mm: number;
  canvas_half_height_mm: number;
  finished: boolean;
  phase: 'idle' | 'tracking' | 'held' | 'waiting_for_exit' | 'outside_dwell' | 'waiting_for_return';
  ghost_segments: TraceSegment[];
  ghost_points: number;
  segments: TraceSegment[];
  points: number;
  first_t_us: number | null;
  last_t_us: number | null;
  shot_t_us: number | null;
  head: TracePoint | null;
  head_color: string;
  legend: { label: string; color: string }[];
  gradient: GradientLegend | null;
  control_us: number;
}

export interface GradientLegend {
  title: string;
  unit: string;
  max: number;
  stops: { offset: number; color: string }[];
  ticks: { value: number; offset: number; label: string }[];
}

/** Control-window metrics of the live trace (`oosst_core::live`). */
export interface LiveMetrics {
  reference_t_us: number;
  window_start_us: number;
  control_ms: number;
  at_shot: boolean;
  aap_x_mm: number | null;
  aap_y_mm: number | null;
  p10_0: number | null;
  p10a0: number | null;
  p10_5: number | null;
  p10a5: number | null;
  speed_mm_s: number | null;
  s1_mm_s: number | null;
  s2_mm_s: number | null;
  l_mm: number;
  hold_mr_mm: number | null;
  aap_off_mm: number | null;
  aap_dev_mm: number | null;
  shot_x_mm: number | null;
  shot_y_mm: number | null;
  aiming_time_s: number | null;
  coverage_pct: number;
}

export interface LiveGraphPoint {
  relative_s: number;
  t_us: number;
  distance_mm: number;
  speed_mm_s: number | null;
  break_before: boolean;
}

export interface WireEvent {
  type: string;
  ch?: string;
  seq?: number;
  t_us?: number;
  data?: unknown;
}

export interface CameraPerformance {
  running: boolean;
  elapsed_s: number;
  captured: number;
  processed: number;
  preview_sent: number;
  capture_fps: number;
  processing_fps: number;
  preview_fps: number;
  processing_mean_us: number;
  driver_gaps: number;
  pipeline_drops: number;
  decode_errors: number;
}

export interface TraceSettingsConfig {
  outside_hold_ms: number;
}

export interface CameraDevice {
  id: string;
  name: string;
  path: string;
  bus: string | null;
  driver: string | null;
  available: boolean;
  diagnostic: string | null;
}

export interface CameraControl {
  id: string;
  name: string;
  kind: string;
  minimum: number;
  maximum: number;
  step: number;
  default: number;
  current: number | boolean | string | null;
  read_only: boolean;
  inactive: boolean;
  grabbed: boolean;
  menu: string[] | null;
  saved_value: number | boolean | string | null;
  reapply_error: string | null;
}

export interface CameraFormat {
  fourcc: string;
  description: string;
  sizes: CameraSize[];
}

export interface CameraSize {
  width: number;
  height: number;
  frame_rates: CameraFrameRate[];
}

export interface CameraFrameRate {
  interval_numerator: number;
  interval_denominator: number;
  fps: number;
  range?: string;
}

export interface CameraModeSetting {
  fourcc: string;
  width: number;
  height: number;
  interval_numerator: number;
  interval_denominator: number;
}

export type CameraDetection =
  | { found: false }
  | { found: true; center_x_px: number; center_y_px: number; radius_px: number; confidence: number };

export interface CameraModes {
  id: string;
  formats: CameraFormat[];
}

export interface CameraSettingsSnapshot {
  schema_version: number;
  selected_device_id: string | null;
  controls: Record<string, Record<string, number | boolean | string | null>>;
  modes: Record<string, CameraModeSetting>;
  calibrations: Record<string, CameraCalibration>;
}

export interface CameraCalibration {
  target_id: string;
  px_per_nominal_mm: number;
  image_width: number;
  image_height: number;
  zero_x_mm: number;
  zero_y_mm: number;
  quality_warning: string | null;
  /** Unix ms of the last save; `null`/absent for older calibrations. */
  saved_unix_ms?: number | null;
}
