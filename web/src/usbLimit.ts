import { t } from './i18n';
import type { CameraRate, UsbLimit } from './types';

/**
 * The next step when the open mode needs more than the USB link gives
 * (FR-CAP-012). A shorter exposure does not help then.
 */
export function usbLimitAdvice({ mode, suggested }: UsbLimit): string {
  return suggested ? t('camera.usbLimit', { mode, suggested }) : t('camera.usbLimitNoMode', { mode });
}

/** The next step of the calibration wizard for a low frame rate. */
export function lowRateAdvice(rate: CameraRate | undefined): string {
  return rate?.usb_limit ? usbLimitAdvice(rate.usb_limit) : t('wizard.imageQuality.fpsAdvice');
}
