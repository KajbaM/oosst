import { t } from './i18n';
import { shotLabel } from './shotNumbers';
import type { HoleDetectionView, HoleStatus, Shot } from './types';

/** The reasons why the zero did not use a hole, in the order of the list. */
const NOT_USED = [
  'low_confidence',
  'too_far',
  'no_change',
  'few_frames',
  'next_shot',
  'zero_failed',
  'not_watched',
] as const satisfies readonly Exclude<HoleStatus, 'used'>[];

/** An offset as "2.1 mm right and 0.4 mm down". */
export function offsetText([x, y]: readonly [number, number]): string {
  return t('holes.offset', {
    x: Math.abs(x).toFixed(1),
    horizontal: t(x < 0 ? 'holes.left' : 'holes.right'),
    y: Math.abs(y).toFixed(1),
    vertical: t(y < 0 ? 'holes.down' : 'holes.up'),
  });
}

/** The lines of the card: the last hole, the zero and the holes that were not used. */
export function holeLines(view: HoleDetectionView, shots: readonly Shot[]): string[] {
  const lines: string[] = [];
  const { last } = view;
  if (last) {
    const record = shots.find((shot) => shot.id === last.shot_id);
    const shot = record ? shotLabel(record, false) : String(last.shot_id + 1);
    lines.push(
      last.status === 'used' && last.delta_mm
        ? t('holes.used', { shot, offset: offsetText(last.delta_mm) })
        : t('holes.notUsed', { shot, reason: t(`holes.reason.${last.status}`) }),
    );
    if (last.step_mm) lines.push(t('holes.step', { offset: offsetText(last.step_mm) }));
    else if (last.holes < last.needed)
      lines.push(t('holes.progress', { holes: last.holes, needed: last.needed }));
  }
  const counts = NOT_USED.filter((status) => view.counts[status]).map((status) =>
    t('holes.count', { reason: t(`holes.reason.${status}`), count: view.counts[status] ?? 0 }),
  );
  if (counts.length > 0) lines.push(t('holes.notUsedList', { list: counts.join(', ') }));
  return lines;
}

/** The live-fire hole detection of the session (FR-CAL-013, A10). */
export default function HoleDetection({
  view,
  shots,
}: {
  view: HoleDetectionView | null | undefined;
  shots: readonly Shot[];
}) {
  if (!view) return null;
  return (
    <section className="hole-detection" aria-label={t('holes.title')} role="status">
      <h3>{t('holes.title')}</h3>
      {holeLines(view, shots).map((line) => (
        <p key={line}>{line}</p>
      ))}
    </section>
  );
}
