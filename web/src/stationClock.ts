import type { Banner } from './Notifications';
import { t } from './i18n';

/**
 * The clock of the station against the clock of this browser (FR-UI-004,
 * docs/13 §2, Q-PI-2). A Raspberry Pi has no real-time clock. Without a
 * time source, it continues after a start with the time of its last stop,
 * and new sessions get a wrong date.
 */

/** A smaller difference shows no banner. */
export const CLOCK_WARN_MS = 5 * 60_000;

/**
 * Station time minus browser time in ms. The station answered between
 * `sent_ms` and `received_ms`, so a time in this interval gives 0: a slow
 * answer, or a computer that slept during the request, is no difference.
 */
export function clockDifference(station_ms: number, sent_ms: number, received_ms: number): number {
  if (station_ms < sent_ms) return station_ms - sent_ms;
  if (station_ms > received_ms) return station_ms - received_ms;
  return 0;
}

/** True when the user must know the difference. */
export function clockDiffers(difference_ms: number | null): difference_ms is number {
  return difference_ms !== null && Math.abs(difference_ms) >= CLOCK_WARN_MS;
}

/** One unit is sufficient: the text must not change at each poll. */
export function differenceText(difference_ms: number): string {
  const minutes = Math.round(Math.abs(difference_ms) / 60_000);
  if (minutes < 120) return t('unit.minValue', { value: minutes });
  const hours = Math.round(minutes / 60);
  return hours < 48 ? t('unit.hValue', { value: hours }) : t('clock.days', { value: Math.round(hours / 24) });
}

/** The banner for a station clock that differs, or null. */
export function clockBanner(difference_ms: number | null): Omit<Banner, 'action'> | null {
  if (!clockDiffers(difference_ms)) return null;
  const difference = differenceText(difference_ms);
  return {
    id: 'clock',
    tone: 'warn',
    text: t(difference_ms < 0 ? 'clock.stationBehind' : 'clock.stationAhead', { difference }),
  };
}
