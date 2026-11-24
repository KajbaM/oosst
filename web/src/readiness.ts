import { t } from './i18n';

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
    requested_fps: number | null;
    delivered_fps: number | null;
    flicker?: { light_hz: number; alias_hz: number; amplitude_pct: number; warn: boolean } | null;
  };
  microphone: ReadinessItem & { device_id: string | null; link: string | null };
  calibration: ReadinessItem & {
    warnings: { kind: 'missing' | 'old' | 'target_changed' | 'scale_not_locked'; age_days?: number }[];
    age_days: number | null;
    max_age_days: number;
  };
  disk: ReadinessItem & { free_bytes: number | null; min_free_bytes: number };
}

const fps = (value: number | null) => (value == null ? '--' : String(Math.round(value)));

/** One line of text per item. */
export function readinessLines(
  readiness: Readiness,
  bytes: (value: number) => string,
): Record<'camera' | 'microphone' | 'calibration' | 'disk', string> {
  const { camera, microphone, calibration, disk } = readiness;
  const cameraLine =
    camera.device_id == null
      ? t('readiness.camera.none')
      : camera.link === 'lost'
        ? t('readiness.camera.lost')
        : camera.flicker?.warn
          ? t('readiness.camera.flicker', {
              hz: camera.flicker.light_hz,
              pct: camera.flicker.amplitude_pct.toFixed(1),
            })
          : camera.status === 'warn'
            ? t('readiness.camera.lowFps', {
                delivered: fps(camera.delivered_fps),
                requested: fps(camera.requested_fps),
              })
            : camera.delivered_fps != null
              ? t('readiness.camera.fps', {
                  delivered: fps(camera.delivered_fps),
                  requested: fps(camera.requested_fps),
                })
              : t('readiness.camera.ready');
  const microphoneLine =
    microphone.device_id == null
      ? t('readiness.microphone.none')
      : microphone.link === 'lost'
        ? t('readiness.microphone.lost')
        : microphone.status === 'ok'
          ? t('readiness.microphone.ready')
          : t('readiness.microphone.idle');
  const calibrationLine =
    calibration.warnings.length === 0
      ? t('readiness.calibration.ready', { days: calibration.age_days ?? 0 })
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
  return { camera: cameraLine, microphone: microphoneLine, calibration: calibrationLine, disk: diskLine };
}
