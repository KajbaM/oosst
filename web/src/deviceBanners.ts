import type { StationDiagnostics } from './diagnostics';
import type { Banner } from './Notifications';

/**
 * Device banners of a live camera session (FR-CAP-008, FR-CAP-012,
 * NFR-REL-003, docs/14 §10). The station detects a lost device and opens
 * it again by itself; the banner shows the reason and that it reconnects.
 */
export type DeviceBanner = Omit<Banner, 'action'>;

/** The reason without a "Camera lost: " or "Microphone lost: " prefix. */
export function lossReason(error: string | null | undefined, prefix: string): string {
  const text = (error ?? '').trim();
  return text.toLowerCase().startsWith(prefix.toLowerCase()) ? text.slice(prefix.length).trim() : text;
}

function reconnecting(retries: number): string {
  return retries > 0 ? `Reconnecting (attempt ${retries + 1})…` : 'Reconnecting…';
}

export function deviceBanners(doc: StationDiagnostics, cameraStalled: boolean): DeviceBanner[] {
  const banners: DeviceBanner[] = [];
  const performance = doc.camera.performance;
  const cameraLink = doc.camera.link;
  if (!doc.camera.selected_device_id) {
    banners.push({ id: 'camera', tone: 'error', text: 'Camera lost: no camera is selected.' });
  } else if (cameraLink?.status === 'lost') {
    const reason = lossReason(cameraLink.last_error, 'Camera lost:') || 'no frames';
    banners.push({
      id: 'camera',
      tone: 'error',
      text: `Camera lost: ${reason}. ${reconnecting(cameraLink.retries)} Pause the session if this takes long.`,
    });
  } else if (!performance?.running || cameraStalled) {
    banners.push({
      id: 'camera',
      tone: 'error',
      text: `Camera lost: no frames from ${doc.camera.selected_device_id}.`,
    });
  } else if (performance.rate?.low && performance.rate.delivered_fps !== null) {
    const rate = performance.rate;
    banners.push({
      id: 'camera-rate',
      tone: 'warn',
      text:
        `Camera delivers ${rate.delivered_fps?.toFixed(1)} fps of the requested ${rate.requested_fps?.toFixed(0)} fps. ` +
        'Turn off auto-exposure priority (Exposure, Dynamic Framerate) or use a shorter exposure.',
    });
  }
  const audioLink = doc.audio.link;
  if (audioLink?.status === 'lost') {
    const reason = lossReason(audioLink.last_error ?? doc.audio.error, 'Microphone lost:') || 'no audio';
    banners.push({
      id: 'microphone',
      tone: 'error',
      text: `Microphone lost: ${reason}. ${reconnecting(audioLink.retries)} No shots are detected.`,
    });
  } else if (doc.audio.error) {
    banners.push({
      id: 'microphone',
      tone: 'error',
      text: `Microphone lost: ${lossReason(doc.audio.error, 'Microphone lost:')}`,
    });
  } else if (!doc.audio.running) {
    banners.push({
      id: 'microphone',
      tone: 'warn',
      text: 'Microphone is not capturing: shots are not detected.',
    });
  }
  return banners;
}
