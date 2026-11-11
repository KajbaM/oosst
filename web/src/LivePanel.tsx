import type { LiveMetrics, Shot } from './types';
import { formatScore } from './score';
import { shotLabel } from './shotNumbers';

interface Props {
  live: LiveMetrics | null;
  controlMs: number;
  onControlMs: (value: number) => void;
  lastShot?: Shot;
}

const CONTROL_CHOICES = [250, 500, 1000, 2000, 3000, 5000];

function value(number: number | null | undefined, digits: number) {
  return typeof number === 'number' && Number.isFinite(number) ? number.toFixed(digits) : '--';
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
 * SCATT control-window metrics of the live trace, evaluated as if the shot
 * were released now and frozen at the shot (values from `oosst_core::live`).
 */
export default function LivePanel({ live, controlMs, onControlMs, lastShot }: Props) {
  const tiles: Tile[] = [
    {
      key: 'p10_0',
      label: '10.0',
      title: 'Share of the control time with the aim inside the 10.0 zone',
      text: value(live?.p10_0, 0),
      unit: '%',
    },
    {
      key: 'p10a0',
      label: '10a0',
      title: 'As 10.0, around the session mean point of impact (absolute ten)',
      text: value(live?.p10a0, 0),
      unit: '%',
    },
    {
      key: 'p10_5',
      label: '10.5',
      title: 'Share of the control time inside the 10.5 zone',
      text: value(live?.p10_5, 0),
      unit: '%',
    },
    {
      key: 'speed',
      label: 'Speed',
      title: 'Mean aim-point speed over the control time (path length / time)',
      text: value(live?.speed_mm_s, 1),
      unit: 'mm/s',
    },
    {
      key: 's2',
      label: 'S2',
      title: 'Mean speed over the last 250 ms',
      text: value(live?.s2_mm_s, 1),
      unit: 'mm/s',
    },
    {
      key: 'l',
      label: 'L',
      title: 'Trace length over the control time',
      text: mm(live?.l_mm),
      unit: 'mm',
    },
    {
      key: 'hold',
      label: 'Hold radius',
      title: 'Mean distance of the aim from the AAP over the control time',
      text: mm(live?.hold_mr_mm),
      unit: 'mm',
    },
    {
      key: 'aap_off',
      label: 'AAP→center',
      title: 'Distance of the average aiming point from the target center',
      text: mm(live?.aap_off_mm),
      unit: 'mm',
    },
    {
      key: 'aap_dev',
      label: 'AAP→shot',
      title: 'Distance between the average aiming point and the shot (release quality)',
      text: mm(live?.aap_dev_mm),
      unit: 'mm',
      accent: true,
    },
    {
      key: 'time',
      label: 'Aiming T',
      title: 'Time since the aim entered the target card',
      text: value(live?.aiming_time_s, 1),
      unit: 's',
    },
  ];
  const lowCoverage = live !== null && live.coverage_pct < 80;
  return (
    <section className="live-panel" aria-label="Live control window metrics">
      <header className="live-panel-heading">
        <span className={`live-state ${live?.at_shot ? 'at-shot' : live ? 'is-live' : ''}`}>
          {live?.at_shot ? `AT SHOT${lastShot ? ` ${shotLabel(lastShot)}` : ''}` : live ? 'LIVE' : 'NO TRACE'}
        </span>
        <label>
          Control time
          <select
            aria-label="Control time"
            value={controlMs}
            onChange={(event) => onControlMs(Number(event.target.value))}
          >
            {CONTROL_CHOICES.map((choice) => (
              <option key={choice} value={choice}>
                {choice / 1000} s
              </option>
            ))}
          </select>
        </label>
        {lastShot && (
          <span className="live-last-shot" title="Last shot score">
            Last <strong>{formatScore(lastShot.score_tenths)}</strong>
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
          Low coverage {value(live?.coverage_pct, 0)} % of the control time
        </p>
      )}
    </section>
  );
}
