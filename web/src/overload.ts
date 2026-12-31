import { t } from './i18n';
import type { CameraOverload } from './types';

/** The part of the frames that the computer was too slow for, and what helps (FR-CAP-016). */
export function overloadText({ pct, suggested }: CameraOverload): string {
  const part = pct.toFixed(0);
  return suggested
    ? t('banners.computerTooSlowMode', { pct: part, suggested })
    : t('banners.computerTooSlow', { pct: part });
}
