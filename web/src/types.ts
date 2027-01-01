import type { TraceSegments } from './traceSegments';

export interface Target {
  id: string;
  name: string;
  rings: { score: number; diameter_mm: number }[];
  black: { diameter_mm: number };
  inner_ten: { rule?: string; reference_diameter_mm: number };
  card: { width_mm: number; height_mm: number };
  default_projectile_diameter_mm: number;
  /** A white dot of the 10-ring size in the black (docs/07 §3). */
  white_center_dot?: boolean;
  /** Horizontal white lines at the left and right edge of the black (docs/07 §2.4). */
  white_aiming_lines?: { length_mm: number; width_mm: number } | null;
  ring_line_width_mm?: number;
}

export type ShotKind = 'match' | 'sighter' | 'practice' | 'calibration';
export type ShotStatus = 'valid' | 'deleted' | 'unscored' | 'excluded';

export interface Shot {
  /** The target face of the shot; missing in an older session (docs/12 §3.4). */
  target_id?: string;
  /** Engine shot id (`shot_id` in commands). */
  id?: number;
  episode_start_us?: number;
  timing_approx?: boolean;
  /** The position is from the nearest sample, not from the exact time (docs/09 §7). */
  pos_approx?: boolean;
  t_us: number;
  /** Stable record number (history key); see `display_number`. */
  number: number;
  x_mm: number;
  y_mm: number;
  score_int: number;
  score_tenths: number;
  inner_ten: boolean;
  kind?: ShotKind;
  status?: ShotStatus;
  out_of_window?: boolean;
  /** Renumbered number within the kind; null while deleted. */
  display_number?: number | null;
  /** Series from the session actor (docs/12 §4), per run and kind. */
  series_index?: number;
  number_in_series?: number | null;
  /** The shots of a full series in the phase of the shot; absent when the phase has none. */
  series_size?: number;
  /** Engine run (phase occurrence); absent in older sessions. */
  run?: number;
  counted_int?: number;
  counted_tenths?: number;
  sound_event_id?: number | null;
  /** `dry`, or the fire mode of the gun type for a live shot (FR-SHOT-015). */
  fire_mode?: 'dry' | 'air' | 'cartridge' | null;
  followthrough_complete?: boolean;
  /** Shot metrics; `shot.metrics_patch` changes the MPI-relative values. */
  metrics?: Record<string, unknown> | null;
}

/** Totals over valid shots from the core (`oosst_core::session::Totals`). */
export interface Totals {
  shots: number;
  total_int: number;
  total_tenths: number;
  inner_tens: number;
  out_of_window: number;
}

export interface SessionSummary {
  by_kind: Partial<Record<ShotKind, Totals>>;
  phases: { run: number; phase_index: number; label: string; by_kind: Partial<Record<ShotKind, Totals>> }[];
  series: { run: number; kind: ShotKind; series_index: number; totals: Totals }[];
  deleted_shots: number;
  unscored_shots: number;
  /** Shots excluded from statistics (FR-SES-005); absent in older summaries. */
  excluded_shots?: number;
  out_of_window_shots: number;
  rejected: Record<string, number>;
  active_us: number;
  paused_us: number;
  issf_conform: boolean;
  /** Why the session is not ISSF-conform (FR-MOD-007); absent in older summaries. */
  nonconformities?: NonConformity[];
}

/** A core conformity reason (docs/12 §7): `{"<reason>": {"step": n}}`. */
export type NonConformity = Partial<Record<NonConformityReason, { step: number }>>;
export type NonConformityReason = 'paused_timed_match' | 'time_extended' | 'wait_skipped';

/** The window of a windowed phase (core `WindowView`). */
export interface WindowView {
  series_index: number;
  cycle: number;
  open: boolean;
  /** Time until the window opens (closed) or closes (open). */
  remaining_us: number;
}

export interface TimerView {
  status: string;
  /** A preset phase, or the target swap break (core `StepKind`). */
  kind?: 'target_swap' | { phase: string } | null;
  label: string | null;
  elapsed_us: number | null;
  remaining_us: number | null;
  /** The open window, or the next window (FR-LIVE-005). */
  window?: WindowView | null;
  /** Shots still needed to fill the phase quota; null without a quota. */
  shots_left?: number | null;
  timer_running: boolean;
  active_us: number;
  preview: boolean;
  sighter: boolean;
}

/** Commands the session engine accepts now (dry-run by the station). */
export interface SessionActions {
  start: boolean;
  cancel: boolean;
  pause: boolean;
  resume: boolean;
  end: boolean;
  preview: boolean;
  sighter: boolean;
  next_phase: boolean;
  skip: boolean;
  target_confirm: boolean;
  undo: boolean;
  /** Changes of a shot; absent in older stations. */
  shot_edit?: boolean;
  discard: boolean;
  discard_undo: boolean;
}

/** One shot decision, accepted or rejected (docs/09 §5.3). */
export interface SoundEvent {
  id: number;
  t_us: number;
  source: 'simulator' | 'camera' | 'audio';
  accepted: boolean;
  reason: string | null;
  message: string;
  shot_id: number | null;
  x_mm: number | null;
  y_mm: number | null;
  promoted?: boolean;
  /** Audio onset on the session clock (docs/16 `sound_event.t_onset_us`). */
  t_onset_us?: number;
  candidate_id?: number;
  /** docs/09 §4 features of an audio candidate, for example `peak_db`. */
  features?: Record<string, unknown>;
  /** Fingerprint similarity (G6), when a fingerprint exists. */
  similarity?: number;
  /** The fire kind label of an audio candidate (FR-SHOT-015). */
  fire_kind?: 'dry' | 'live';
  /** `dry`, or the fire mode of the gun type for a live candidate (FR-SHOT-015). */
  fire_mode?: 'dry' | 'air' | 'cartridge';
  /** The similarity to the taught dry shot, when it exists (FR-SHOT-005). */
  similarity_dry?: number;
  /** The similarity to the taught live shot, when it exists (FR-SHOT-005). */
  similarity_live?: number;
}

export interface AuditRecord {
  action: 'undo' | 'delete' | 'restore' | 'change_kind' | 'rescore';
  shot_id: number;
  t_us: number;
}

export interface PresetSummary {
  id: string;
  name: string;
  /** `builtin` presets are read-only (FR-MOD-005, docs/17 §4.3). */
  source: 'builtin' | 'custom' | 'imported';
  start: 'auto' | 'manual';
  phases: { kind: string; label: string; shot_kind: ShotKind | null }[];
}

export interface Snapshot {
  session_id: string | null;
  status: 'idle' | 'created' | 'running' | 'paused' | 'ended' | 'recovered' | 'discarded';
  title: string;
  target_id: string;
  input_mode: 'simulator' | 'camera';
  /** Active time without pauses (from the core). */
  elapsed_us: number;
  /** Session clock of every `t_us`, pauses included. */
  now_us?: number;
  /** The metric settings from the creation of the session (FR-MET-002); not in an older session. */
  metric_settings?: unknown;
  /** The full list in REST and History; the last 20 shots in `state` (FR-NET-010). */
  shots: Shot[];
  /** The number of earlier shots that a `state` message leaves out (FR-NET-010). */
  shots_offset?: number;
  /** The revision of the shot list (FR-NET-010). */
  shots_revision?: number;
  zero_x_mm?: number;
  zero_y_mm?: number;
  corrections?: CorrectionRecord[];
  /** Not there without a proposal. */
  zero_proposal?: ZeroProposal;
  preset_id?: string | null;
  preset_name?: string | null;
  timer?: TimerView | null;
  summary?: SessionSummary | null;
  /** Match shot numbers with an elimination point after them (FR-MOD-006). */
  elimination_points?: number[];
  preview?: boolean;
  sighter?: boolean;
  /** The kind that a shot gets now; not there when the session accepts no shots. */
  shot_kind?: ShotKind;
  actions?: SessionActions;
  audit?: AuditRecord[];
  /** The full list in REST and History; the last 20 in `state` (FR-NET-011). */
  sound_events?: SoundEvent[];
  /** The number of earlier sound events that a `state` message leaves out (FR-NET-011). */
  sound_events_offset?: number;
  rejections?: Record<string, number>;
  /** Audio snippets over the limit of the session (FR-SHOT-009). */
  snippets_capped?: number;
  /** Audio snippets without a decision in time (FR-SHOT-009). */
  snippets_dropped?: number;
  /** The number of earlier episodes that a `state` message leaves out (FR-NET-011). */
  episodes_offset?: number;
  episodes_discarded?: number;
  discard_at_us?: number | null;
  /** Effective projectile diameter (FR-SCO-006). */
  projectile_mm?: number | null;
  shooter_id?: string | null;
  /** The shooter name at the session start (FR-HUB-006). */
  shooter_name?: string | null;
  equipment_id?: string | null;
  discipline_id?: string | null;
  fire_mode?: 'dry' | 'air' | 'cartridge' | 'mixed' | null;
  /** The target-swap break that runs now (FR-MOD-008). */
  target_swap?: TargetSwapView | null;
  /** Target-swap breaks that `timer.skip` ended without a scale (A10). */
  swap_skips_without_scale?: number;
  /** Target-swap breaks whose calibration profile the library did not store (A10). */
  swap_profile_failures?: number;
  /** The faces of a session with a target swap, the first one first (docs/12 §3.4). */
  faces?: { target_id: string; projectile_mm: number; target: Target }[];
  warnings?: SessionWarning[];
  /** The live-fire hole detection. Left out without a result (FR-CAL-013). */
  hole_detection?: HoleDetectionView | null;
  /** Session metadata (FR-SES-008). The station leaves out an empty value. */
  notes?: string;
  tags?: string[];
  conditions?: Record<string, string>;
}

/** A target-swap break (FR-MOD-008, docs/12 §3.4). */
export interface TargetSwapView {
  from: string;
  to: string;
  /** The calibration profile of the equipment and the new target. */
  profile_id: string | null;
  /** The new target has a scale. Confirm needs it. */
  scale: boolean;
}

/** What happened to the hole of a live shot (FR-CAL-013). */
export type HoleStatus =
  | 'used'
  | 'low_confidence'
  | 'too_far'
  | 'no_change'
  | 'few_frames'
  | 'next_shot'
  | 'zero_failed'
  | 'not_watched';

/** The hole of one live shot (docs/10 §6.6a). */
export interface HoleResult {
  shot_id: number;
  status: HoleStatus;
  hole_mm: [number, number] | null;
  /** Hole − recorded shot, nominal mm. */
  delta_mm: [number, number] | null;
  confidence: number | null;
  /** The holes in the median, and the number that a zero step needs. */
  holes: number;
  needed: number;
  step_mm: [number, number] | null;
}

/** The hole detection of the session (A10). */
export interface HoleDetectionView {
  counts: Partial<Record<HoleStatus, number>>;
  steps: number;
  last: HoleResult | null;
}

/** A warning of the session (A10). */
export interface SessionWarning {
  code: string;
  target_id: string;
  t_us: number;
  message: string;
  /** `av_drift`: the median time from the shot sound to the recoil, µs. */
  delay_us?: number;
}

/** A built-in discipline (`GET /api/v1/disciplines`, `data/disciplines.json`). */
export interface Discipline {
  id: string;
  name: string;
  target_id: string;
  projectile_diameter_mm: number;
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

/** The zero change after the calibration shots of a quick zero (FR-CAL-018). */
export interface ZeroProposal {
  shot_ids: number[];
  dx_mm: number;
  dy_mm: number;
  large: boolean;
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

/** The state of a trace without its segments (`LiveTrace.state_json`). */
export interface TraceState {
  outside_elapsed_us: number;
  outside_required_us: number;
  canvas_half_width_mm: number;
  canvas_half_height_mm: number;
  finished: boolean;
  phase: 'idle' | 'tracking' | 'held' | 'waiting_for_exit' | 'outside_dwell' | 'waiting_for_return';
  ghost_points: number;
  points: number;
  first_t_us: number | null;
  last_t_us: number | null;
  shot_t_us: number | null;
  head: TracePoint | null;
  head_color: string;
  legend: { label: string; color: string }[];
  gradient: GradientLegend | null;
  control_us: number;
  /** The drawn aim point is in the 10.0 zone and `display.on_target_glow` is on (FR-LIVE-002). */
  on_target: boolean;
}

/** A trace with its segments, for a drawing. */
export interface TraceRender extends TraceState {
  segments: TraceSegments;
  /** The segments of the previous trace. */
  ghost_segments: TraceSegments;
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

export interface WireEvent {
  type: string;
  ch?: string;
  seq?: number;
  t_us?: number;
  data?: unknown;
}

export interface CameraPerformance {
  /** The number of the capture: a new value means that the camera started again. */
  run: number;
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
  /** The damaged frames of the last 5 s (FR-CAP-013); absent in older stations. */
  damage?: CameraDamage | null;
  /** The frames that this computer did not process in the last 5 s (FR-CAP-016); absent in older stations. */
  overload?: CameraOverload | null;
  /** Requested and delivered rate (FR-CAP-012); absent in older stations. */
  rate?: CameraRate;
  /** Light modulation of the last 2 s (FR-PAR-011); null before 1 s of frames. */
  flicker?: { light_hz: number; alias_hz: number; amplitude_pct: number; warn: boolean } | null;
  /** Image quality of the tracked circle (FR-CAL-003); null before a detection and after a lost target. */
  image_quality?: {
    edge_width_px: number | null;
    /** The edge width of a sharp image is below this value; absent in older stations. */
    edge_width_limit_px?: number;
    /** Focus value of the edge width, 0 to 100 %, and the value at the limit of a sharp edge. */
    focus_pct: number | null;
    focus_target_pct: number;
    contrast: number | null;
    blur_mm: number | null;
    sharp: boolean;
    contrast_ok: boolean;
    exposure_ok: boolean;
  } | null;
  /** Why the capture stopped, when it stopped with an error. */
  error?: string | null;
}

/** The part of the frames that lost data on the way from the camera (FR-CAP-013). */
export interface CameraDamage {
  frames: number;
  damaged: number;
  pct: number;
  /** So many frames are damaged that the trace has gaps. */
  warn: boolean;
  /** Why the station refused the last damaged frame. */
  reason: string | null;
  /** The damaged frames of this capture that the driver marked. */
  driver_marked: number;
}

/** The part of the camera frames that the computer was too slow for (FR-CAP-016). */
export interface CameraOverload {
  frames: number;
  dropped: number;
  pct: number;
  /** The computer is too slow for the camera mode. */
  warn: boolean;
  /** With the warning: a mode that the computer can process, if the station knows one. */
  suggested?: string | null;
}

/** Delivered frame rate against the mode rate (FR-CAP-012). */
export interface CameraRate {
  requested_fps: number | null;
  delivered_fps: number | null;
  delivered_pct: number | null;
  warn_pct: number;
  /** The delivered rate is below `warn_pct` % of the requested rate. */
  low: boolean;
  /** The delivered rate is above `200 - warn_pct` % of the requested rate: the mode rate did not apply. */
  high: boolean;
  /** The open mode needs more than the USB link gives; absent in older stations. */
  usb_limit?: UsbLimit | null;
}

/** The mode in use and a mode of the camera that fits the USB link, when the station knows one. */
export interface UsbLimit {
  mode: string;
  suggested: string | null;
}

/** Connection state of a device (FR-CAP-008, NFR-REL-003). */
export interface DeviceLinkState {
  status: 'idle' | 'connected' | 'lost';
  device_id: string | null;
  present: boolean | null;
  since_unix_ms: number | null;
  losses: number;
  recoveries: number;
  retries: number;
  last_error: string | null;
  last_detection_ms: number | null;
  last_outage_ms: number | null;
}

/** USB identity of a device (FR-CAP-001). */
export interface DeviceIdentity {
  name: string;
  vendor_id: string | null;
  product_id: string | null;
  serial: string | null;
  product: string | null;
  usb_port: string | null;
  interface: number | null;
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
  identity?: DeviceIdentity | null;
  /** USB link speed, Mbit/s (480 = USB 2.0). */
  usb_speed_mbps?: number | null;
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
  /** Why the control cannot be changed now, for example "Inactive while Auto Exposure is on". */
  disabled_reason?: string | null;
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
  /** USB bandwidth of this mode (FR-CAP-002). */
  bandwidth?: ModeBandwidth;
}

export interface ModeBandwidth {
  estimate_mb_s: number | null;
  budget_mb_s: number | null;
  level: 'ok' | 'tight' | 'insufficient' | 'unknown';
  /** A lower mode that fits, when this mode does not. */
  suggested: CameraModeSetting | null;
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
  | {
      found: true;
      center_x_px: number;
      center_y_px: number;
      radius_px: number;
      confidence: number;
      /** The station checks the confidence gate and the smallest disc (NFR-ACC-003). */
      quality: 'ok' | 'low_confidence' | 'too_small';
    };

export interface CameraModes {
  id: string;
  formats: CameraFormat[];
  usb?: { speed_mbps: number | null; budget_mb_s: number | null };
  /** The mode in use when the camera does not have its saved mode now (FR-CAP-002). */
  fallback_mode?: CameraModeSetting | null;
  /** The mode that the camera uses or opens in; `null` without a mode (FR-CAP-002). */
  start_mode?: CameraModeSetting | null;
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
  /** Radius of the disc at the scale lock, px; `null`/absent for older calibrations. */
  radius_px?: number | null;
  /** Unix ms of the last save; `null`/absent for older calibrations. */
  saved_unix_ms?: number | null;
}

/** Shooter profile (docs/16 §4.1, docs/17 §4.3; FR-PRO-001). */
export type ShooterSide = 'right' | 'left';

export interface Shooter {
  id: string;
  name: string;
  handedness: ShooterSide;
  dominant_eye: ShooterSide;
  birth_year: number | null;
  notes: string;
  prefs: Record<string, unknown>;
  created_utc: string;
  archived: boolean;
}

/** Gun type of an equipment profile (docs/16 §4.1). */
export type GunType = 'air_pistol' | 'air_rifle' | 'pistol_22' | 'rifle_22' | 'pistol_cf' | 'other';

/** Equipment profile (docs/16 §4.1, §4.7a, docs/17 §4.3; FR-PRO-002). */
export interface EquipmentProfile {
  id: string;
  shooter_id: string | null;
  name: string;
  gun_type: GunType;
  camera: Record<string, unknown>;
  detection: Record<string, unknown>;
  audio: Record<string, unknown>;
  fingerprints: Record<string, unknown>;
  projectile_mm: number | null;
  notes: string;
  created_utc: string;
  updated_utc: string;
}
