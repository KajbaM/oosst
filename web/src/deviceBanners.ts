import type { StationDiagnostics } from './diagnostics';
import type { Banner } from './Notifications';
import { t } from './i18n';
import { overloadText } from './overload';
import { usbLimitAdvice } from './usbLimit';

/**
 * Device banners of a live camera session (FR-CAP-008, FR-CAP-012,
 * NFR-REL-003, docs/14 §10). The station detects a lost device and opens
 * it again by itself; the banner shows the reason and that it reconnects.
 * The station stops the session capture while the session is paused, so a
 * paused session gets no "no frames" banner and no frame rate warning.
 * A session that starts or continues opens the camera first: that is no loss.
 */
export type DeviceBanner = Omit<Banner, 'action'>;

/**
 * The reason without a "Camera lost: " or "Microphone lost: " prefix and
 * without its last period: the banner text has the period.
 */
export function lossReason(error: string | null | undefined, prefix: string): string {
  const text = (error ?? '').trim().replace(/\.$/, '');
  return text.toLowerCase().startsWith(prefix.toLowerCase()) ? text.slice(prefix.length).trim() : text;
}

function reconnecting(retries: number): string {
  return retries > 0 ? t('banners.reconnectingAttempt', { value: retries + 1 }) : t('banners.reconnecting');
}

export function deviceBanners(
  doc: StationDiagnostics,
  cameraStalled: boolean,
  paused: boolean,
): DeviceBanner[] {
  const banners: DeviceBanner[] = [];
  const performance = doc.camera.performance;
  const cameraLink = doc.camera.link;
  if (!doc.camera.selected_device_id) {
    banners.push({ id: 'camera', tone: 'error', text: t('banners.cameraLostNoCamera') });
  } else if (cameraLink?.status === 'lost') {
    const reason = lossReason(cameraLink.last_error, 'Camera lost:') || t('banners.noFrames');
    banners.push({
      id: 'camera',
      tone: 'error',
      text: t('banners.cameraLostPauseSession', { reason, reconnecting: reconnecting(cameraLink.retries) }),
    });
  } else if (paused) {
    // No capture runs during a pause (FR-CAP-008); the camera is not lost.
  } else if (cameraLink?.status === 'idle' && !cameraStalled) {
    // The station opens the camera. A failed open gives the link status `lost`.
  } else if (!performance?.running || cameraStalled) {
    banners.push({
      id: 'camera',
      tone: 'error',
      text: t('banners.cameraLostNoFrames', { selected_device_id: doc.camera.selected_device_id }),
    });
  } else if (performance.damage?.warn) {
    // Before the rate: a full USB link can also lower the rate.
    banners.push({
      id: 'camera-damage',
      tone: 'warn',
      text: t('banners.cameraFramesDamaged', { pct: performance.damage.pct.toFixed(0) }),
    });
  } else if (performance.overload?.warn) {
    banners.push({
      id: 'camera-overload',
      tone: 'warn',
      text: overloadText(performance.overload),
    });
  } else if (performance.rate?.low && performance.rate.delivered_fps !== null) {
    const rate = performance.rate;
    banners.push({
      id: 'camera-rate',
      tone: 'warn',
      text: t(rate.usb_limit ? 'banners.cameraUsbLimit' : 'banners.cameraDeliversFpsRequested', {
        delivered_fps: rate.delivered_fps?.toFixed(1),
        requested_fps: rate.requested_fps?.toFixed(0),
        ...(rate.usb_limit && { advice: usbLimitAdvice(rate.usb_limit) }),
      }),
    });
  } else if (performance.rate?.high && performance.rate.delivered_fps !== null) {
    const rate = performance.rate;
    banners.push({
      id: 'camera-rate',
      tone: 'warn',
      text: t('banners.cameraDeliversMoreFps', {
        delivered_fps: rate.delivered_fps?.toFixed(1),
        requested_fps: rate.requested_fps?.toFixed(0),
      }),
    });
  }
  const audioLink = doc.audio.link;
  if (audioLink?.status === 'lost') {
    const reason =
      lossReason(audioLink.last_error ?? doc.audio.error, 'Microphone lost:') || t('banners.noAudio');
    banners.push({
      id: 'microphone',
      tone: 'error',
      text: t('banners.microphoneLostNoShots', { reason, reconnecting: reconnecting(audioLink.retries) }),
    });
  } else if (doc.audio.error) {
    banners.push({
      id: 'microphone',
      tone: 'error',
      text: t('banners.microphoneLost', { lossReason: lossReason(doc.audio.error, 'Microphone lost:') }),
    });
  } else if (!doc.audio.running && doc.audio.stopped_by_user !== false) {
    // Else the station opens the microphone for the session (FR-CAP-009).
    banners.push({
      id: 'microphone',
      tone: 'warn',
      text: t('banners.microphoneNotCapturingShots'),
    });
  } else if (doc.audio.running && doc.audio.input?.device && doc.audio.input.moved_from) {
    // The user did not select this microphone (FR-CAP-014).
    const { device, moved_from: former } = doc.audio.input;
    banners.push({
      id: 'microphone-moved',
      tone: 'warn',
      text: t('banners.microphoneMoved', { name: device.name, former: former.name }),
    });
  }
  return banners;
}
