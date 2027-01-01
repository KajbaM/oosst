import { t, tCount } from './i18n';
import type { Banner } from './Notifications';
import { bannerGroup, readinessGroup, type SettingsGroup } from './settingsGroups';
import type { Snapshot, UsbLimit } from './types';
import { usbLimitAdvice } from './usbLimit';

/** The age of the calibration in whole days. */
function calibrationAge(days: number): string {
  return days === 0
    ? t('readiness.calibration.today')
    : tCount('readiness.calibration.ready', days, { days });
}

/**
 * The answer of `GET /api/v1/readiness` (FR-PRO-003, FR-CAL-016). The
 * station decides each status; this module only turns the facts into text.
 */
export type ReadinessStatus = 'ok' | 'warn' | 'fail';

export interface ReadinessItem {
  status: ReadinessStatus;
}

export interface Readiness {
  camera: ReadinessItem & {
    device_id: string | null;
    link: string | null;
    /** `false` when the camera is not connected, also when no capture runs. */
    present?: boolean | null;
    /** Why a connected device gives no data, for example a privacy setting. */
    error?: string | null;
    requested_fps: number | null;
    delivered_fps: number | null;
    /** The camera delivers more frames than the mode requests (FR-CAP-012). */
    rate_high: boolean;
    /** The open mode needs more than the USB link gives (FR-CAP-012). */
    usb_limit?: UsbLimit | null;
    /** The camera does not have its saved mode now, and uses another one (FR-CAP-002). */
    mode_fallback?: { saved: string; used: string } | null;
    flicker?: { light_hz: number; alias_hz: number; amplitude_pct: number; warn: boolean } | null;
  };
  microphone: ReadinessItem & {
    device_id: string | null;
    link: string | null;
    /** The microphone that gives the sound, or null before the first capture (FR-CAP-014). */
    name?: string | null;
    /** Sound arrives. Without it, a camera session opens the microphone. */
    running?: boolean;
    present?: boolean | null;
    stopped_by_user?: boolean;
    error?: string | null;
  };
  calibration: ReadinessItem & {
    warnings: {
      kind: 'missing' | 'old' | 'target_changed' | 'scale_missing' | 'scale_not_locked' | 'target_size';
      age_days?: number;
    }[];
    age_days: number | null;
    max_age_days: number;
    /** The simulated camera uses the calibration of its scenario. */
    simulated?: boolean;
  };
  disk: ReadinessItem & { free_bytes: number | null; min_free_bytes: number };
  /** The selected sensors (FR-SEN-006); missing without a selected sensor. */
  sensors?: ReadinessItem & { devices: { name: string; connected: boolean; error: string | null }[] };
}

const fps = (value: number | null) => (value == null ? '--' : String(Math.round(value)));

/** One line of text per item; `sensors` only with a selected sensor. */
export function readinessLines(
  readiness: Readiness,
  bytes: (value: number) => string,
): Record<Exclude<ReadinessKey, 'sensors'>, string> & { sensors?: string } {
  const { camera, microphone, calibration, disk, sensors } = readiness;
  const cameraLine =
    camera.device_id == null
      ? t('readiness.camera.none')
      : camera.link === 'lost' || camera.present === false
        ? camera.error
          ? t('readiness.camera.error', { error: camera.error })
          : t('readiness.camera.lost')
        : camera.mode_fallback
          ? t('readiness.camera.modeFallback', camera.mode_fallback)
          : camera.flicker?.warn
            ? t('readiness.camera.flicker', {
                hz: camera.flicker.light_hz,
                pct: camera.flicker.amplitude_pct.toFixed(1),
              })
            : camera.status === 'warn' && camera.rate_high
              ? t('readiness.camera.highFps', {
                  delivered: fps(camera.delivered_fps),
                  requested: fps(camera.requested_fps),
                })
              : camera.status === 'warn'
                ? t(camera.usb_limit ? 'readiness.camera.usbLimit' : 'readiness.camera.lowFps', {
                    delivered: fps(camera.delivered_fps),
                    requested: fps(camera.requested_fps),
                    ...(camera.usb_limit && { advice: usbLimitAdvice(camera.usb_limit) }),
                  })
                : camera.delivered_fps != null
                  ? t('readiness.camera.fps', {
                      delivered: fps(camera.delivered_fps),
                      requested: fps(camera.requested_fps),
                    })
                  : t('readiness.camera.ready');
  const microphoneLine = microphone.error
    ? t('readiness.microphone.error', { error: microphone.error })
    : microphone.device_id == null
      ? t('readiness.microphone.none')
      : microphone.link === 'lost' || microphone.present === false
        ? t('readiness.microphone.lost')
        : microphone.stopped_by_user
          ? t('readiness.microphone.stopped')
          : microphone.status !== 'ok'
            ? t('readiness.microphone.idle')
            : microphone.running === false
              ? t('readiness.microphone.selected')
              : microphone.name
                ? t('readiness.microphone.running', { name: microphone.name })
                : t('readiness.microphone.ready');
  const calibrationLine =
    calibration.warnings.length === 0
      ? calibration.simulated
        ? t('readiness.calibration.simulated')
        : calibrationAge(calibration.age_days ?? 0)
      : calibration.warnings
          .map((warning) =>
            warning.kind === 'old'
              ? t('readiness.calibration.old', {
                  days: warning.age_days ?? calibration.age_days ?? 0,
                  max: calibration.max_age_days,
                })
              : t(`readiness.calibration.${warning.kind}`),
          )
          .join(' ');
  const diskLine =
    disk.free_bytes == null
      ? t('readiness.disk.unknown')
      : disk.status === 'fail'
        ? t('readiness.disk.low', { free: bytes(disk.free_bytes), min: bytes(disk.min_free_bytes) })
        : t('readiness.disk.free', { free: bytes(disk.free_bytes) });
  const away = (sensors?.devices ?? []).filter((device) => !device.connected);
  const sensorLine = away.length
    ? away
        .map(({ name, error }) => [t('readiness.sensors.away', { name }), error].filter(Boolean).join(' '))
        .join(' ')
    : sensors && t('readiness.sensors.ready', { count: sensors.devices.length });
  return {
    camera: cameraLine,
    microphone: microphoneLine,
    calibration: calibrationLine,
    disk: diskLine,
    sensors: sensorLine,
  };
}

/** The items, in the order of the checklist and of the banner line. */
const READINESS_ITEMS = ['camera', 'microphone', 'calibration', 'disk', 'sensors'] as const;

export type ReadinessKey = (typeof READINESS_ITEMS)[number];

/** The items of this answer: a station without a selected sensor has no `sensors`. */
export function readinessItems(readiness: Readiness): { key: ReadinessKey; status: ReadinessStatus }[] {
  return READINESS_ITEMS.flatMap((key) => {
    const item = readiness[key];
    return item ? [{ key, status: item.status }] : [];
  });
}

const RANK: Record<ReadinessStatus, number> = { ok: 0, warn: 1, fail: 2 };

/** The worst status of the items (FR-PRO-003). */
export function worstStatus(readiness: Readiness): ReadinessStatus {
  return readinessItems(readiness).reduce<ReadinessStatus>(
    (worst, { status }) => (RANK[status] > RANK[worst] ? status : worst),
    'ok',
  );
}

/**
 * Whether a session runs (docs/21 A-RDY-1): a session that is not `ended`
 * or `recovered`. When no session runs, the top bar shows the readiness.
 */
export function sessionRuns(snapshot: Pick<Snapshot, 'session_id' | 'status'>): boolean {
  return Boolean(snapshot.session_id) && snapshot.status !== 'ended' && snapshot.status !== 'recovered';
}

/** Whether the station accepts a change of a shot now: not in a discarded session (FR-SES-006). */
export function acceptsShotEdits({ session_id, actions }: Pick<Snapshot, 'session_id' | 'actions'>): boolean {
  return Boolean(session_id) && actions?.shot_edit !== false;
}

/** The level of the indicator, as the footer levels (FR-UI-001). */
export type IndicatorLevel = 'ok' | 'warn' | 'error' | 'unknown';

/**
 * The top-bar indicator (FR-PRO-003, docs/21 A-RDY-5). While a session runs,
 * it shows the input source. Else it shows the worst readiness status and
 * opens the checklist.
 */
export type TopBarIndicator =
  | { kind: 'source'; text: string }
  | { kind: 'readiness'; level: IndicatorLevel; status: ReadinessStatus | null; text: string };

const LEVEL: Record<ReadinessStatus, IndicatorLevel> = { ok: 'ok', warn: 'warn', fail: 'error' };

export function topBarIndicator(input: {
  sessionRuns: boolean;
  inputMode: Snapshot['input_mode'];
  readiness: Readiness | null;
  /** The last readiness check failed. */
  error: boolean;
}): TopBarIndicator {
  if (input.sessionRuns)
    return {
      kind: 'source',
      text: input.inputMode === 'camera' ? t('app.cameraInput') : t('app.simulatorCaps'),
    };
  // A station that does not answer needs a check: the checklist tells the reason.
  const status = input.readiness ? worstStatus(input.readiness) : input.error ? 'warn' : null;
  if (status === null)
    return { kind: 'readiness', level: 'unknown', status: null, text: t('readiness.title') };
  return { kind: 'readiness', level: LEVEL[status], status, text: t(`readiness.status.${status}`) };
}

/** The id of the readiness line in the banner stack (FR-UI-004). */
export const READINESS_BANNER_ID = 'readiness';

/** The Live banner line of the failed items, with the settings group that fixes the first. */
export interface ReadinessLine {
  item: ReadinessKey;
  group: SettingsGroup;
  text: string;
}

/**
 * The Live banner line (FR-PRO-003, docs/21 A-RDY-5): the next step of the
 * first `fail` item in the order of the checklist, and "+N more" for the
 * other failed items. A `warn` item gives no line.
 */
export function readinessLine(readiness: Readiness, bytes: (value: number) => string): ReadinessLine | null {
  const failed = readinessItems(readiness).filter(({ status }) => status === 'fail');
  const item = failed.at(0)?.key;
  if (item === undefined) return null;
  const step = readinessLines(readiness, bytes)[item] ?? '';
  const more = failed.length - 1;
  return {
    item,
    group: readinessGroup(item),
    text: more > 0 ? t('readiness.lineMore', { text: step, count: more }) : step,
  };
}

/**
 * The banners with the readiness line. A station banner of the same
 * settings group gives no second line and no second "Open settings"
 * (FR-PRO-003): the readiness line takes its place.
 */
export function withReadinessLine(
  banners: Omit<Banner, 'action'>[],
  line: ReadinessLine | null,
): Omit<Banner, 'action'>[] {
  if (!line) return banners;
  return [
    ...banners.filter((banner) => bannerGroup(banner.id) !== line.group),
    { id: READINESS_BANNER_ID, tone: 'error', text: line.text },
  ];
}
