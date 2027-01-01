import { useLiveView } from './liveView';
import type { Shot } from './types';
import { formatShotScore, useScoreMode } from './scoreMode';
import { shotLabel } from './shotNumbers';
import { t } from './i18n';
import { fixed } from './decimalText';

interface Props {
  controlMs: number;
  onControlMs: (value: number) => void;
  lastShot?: Shot;
}

const CONTROL_CHOICES = [250, 500, 1000, 2000, 3000, 5000];

function value(number: number | null | undefined, digits: number) {
  return typeof number === 'number' && Number.isFinite(number) ? fixed(number, digits) : '--';
}

/** Distance in mm with precision suited to the magnitude (rifle vs pistol). */
function mm(number: number | null | undefined) {
  return value(number, typeof number === 'number' && Math.abs(number) < 10 ? 2 : 1);
}

interface Tile {
  key: string;
  label: string;
  title: string;
  text: string;
  unit: string;
  accent?: boolean;
}

/**
 * Classic control-window metrics of the live trace, evaluated as if the shot
 * were released now and frozen at the shot (values from `oosst_core::live`).
 */
export default function LivePanel({ controlMs, onControlMs, lastShot }: Props) {
  const [scoreMode] = useScoreMode();
  const live = useLiveView()?.live ?? null;
  const tiles: Tile[] = [
    {
      key: 'p10_0',
      label: '10.0',
      title: t('live.shareControlTimeAim'),
      text: value(live?.p10_0, 0),
      unit: '%',
    },
    {
      key: 'p10a0',
      label: t('live.p10a0Label'),
      title: t('live.n100AroundSession'),
      text: value(live?.p10a0, 0),
      unit: '%',
    },
    {
      key: 'p10_5',
      label: '10.5',
      title: t('live.shareControlTimeInside'),
      text: value(live?.p10_5, 0),
      unit: '%',
    },
    {
      key: 'speed',
      label: t('live.speed'),
      title: t('live.meanAimPointSpeed'),
      text: value(live?.speed_mm_s, 1),
      unit: 'mm/s',
    },
    {
      key: 's2',
      label: t('live.s2Label'),
      title: t('live.meanSpeedOverLast'),
      text: value(live?.s2_mm_s, 1),
      unit: 'mm/s',
    },
    {
      key: 'l',
      label: t('live.lLabel'),
      title: t('live.traceLengthOverControl'),
      text: mm(live?.l_mm),
      unit: 'mm',
    },
    {
      key: 'hold',
      label: t('live.holdRadius'),
      title: t('live.meanDistanceAimAap'),
      text: mm(live?.hold_mr_mm),
      unit: 'mm',
    },
    {
      key: 'aap_off',
      label: t('live.aapCenter'),
      title: t('live.distanceAverageAimingPoint'),
      text: mm(live?.aap_off_mm),
      unit: 'mm',
    },
    {
      key: 'aap_dev',
      label: t('live.aapShot'),
      title: t('live.distanceBetweenAverageAiming'),
      text: mm(live?.aap_dev_mm),
      unit: 'mm',
      accent: true,
    },
    {
      key: 'time',
      label: t('live.aimingT'),
      title: t('live.timeSinceAimEntered'),
      text: value(live?.aiming_time_s, 1),
      unit: 's',
    },
  ];
  const lowCoverage = live !== null && live.coverage_pct < 80;
  return (
    <section className="live-panel" aria-label={t('live.liveControlWindowMetrics')}>
      <header className="live-panel-heading">
        <span className={`live-state ${live?.at_shot ? 'at-shot' : live ? 'is-live' : ''}`}>
          {live?.at_shot
            ? lastShot
              ? t('live.atShotLabel', { shot: shotLabel(lastShot) })
              : t('live.atShot')
            : live
              ? t('live.live')
              : t('live.noTrace')}
        </span>
        <label>
          {t('live.controlTime')}
          <select
            aria-label={t('live.controlTime')}
            value={controlMs}
            onChange={(event) => onControlMs(Number(event.target.value))}
          >
            {CONTROL_CHOICES.map((choice) => (
              <option key={choice} value={choice}>
                {t('unit.sValue', { value: choice / 1000 })}
              </option>
            ))}
          </select>
        </label>
        {lastShot && (
          <span className="live-last-shot" title={t('live.lastShotScore')}>
            {t('live.last')} <strong>{formatShotScore(lastShot, scoreMode)}</strong>
          </span>
        )}
      </header>
      <dl className="live-tiles">
        {tiles.map((tile) => (
          <div key={tile.key} className={tile.accent ? 'live-tile accent' : 'live-tile'} title={tile.title}>
            <dt>{tile.label}</dt>
            <dd data-metric={tile.key}>
              {tile.text}
              <small>{tile.unit}</small>
            </dd>
          </div>
        ))}
      </dl>
      {lowCoverage && (
        <p className="live-coverage" role="status">
          {t('live.lowCoverageControlTime', { percent: value(live?.coverage_pct, 0) })}
        </p>
      )}
    </section>
  );
}
