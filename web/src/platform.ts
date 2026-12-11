import { hasMessage, t } from './i18n';

/**
 * `platform` of `GET /api/v1/info` (docs/17 §4.1, NFR-PORT-001): the
 * operating system of the station and its camera back end (`v4l2`,
 * `media_foundation`, `simulator` or `none`).
 */
export interface StationPlatform {
  os: string;
  camera_backend: string;
}

/** The platform of an `/api/v1/info` answer, or null (older station). */
export function parsePlatform(info: unknown): StationPlatform | null {
  if (typeof info !== 'object' || info === null) return null;
  const platform = (info as { platform?: unknown }).platform;
  if (typeof platform !== 'object' || platform === null) return null;
  const { os, camera_backend } = platform as Record<string, unknown>;
  if (typeof os !== 'string' || typeof camera_backend !== 'string') return null;
  return { os, camera_backend };
}

/**
 * The name of a camera back end. A missing back end gives a neutral name,
 * so a Windows user never sees a Linux name. An unknown back end shows
 * its id.
 */
export function cameraBackendLabel(backend: string | null | undefined): string {
  if (!backend) return t('platform.backend.unknown');
  const key = `platform.backend.${backend}`;
  return hasMessage(key) ? t(key) : backend;
}

/** The text of an empty camera list, with the back end when it is known. */
export function noCamerasText(backend: string | null | undefined): string {
  return backend
    ? t('camera.noDevicesFoundBackend', { backend: cameraBackendLabel(backend) })
    : t('camera.noDevicesFound');
}

/**
 * The transport of a device of `GET /api/v1/devices/sources`: the name of
 * a camera back end, else the id (for example `audio`).
 */
export function transportLabel(transport: string): string {
  const key = `platform.backend.${transport}`;
  return hasMessage(key) ? t(key) : transport;
}
