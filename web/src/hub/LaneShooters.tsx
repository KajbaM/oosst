import { useId } from 'react';
import { t } from '../i18n';
import type { RangeLane } from './rangeModel';

/**
 * The start list of the range bar (FR-HUB-008, docs/13 §5.4): one name
 * field for each selected lane, with the shooters of the hub as
 * suggestions. An empty field gives a session without a shooter.
 */
export default function LaneShooters({
  lanes,
  names,
  known,
  onName,
}: {
  lanes: RangeLane[];
  /** The shown name of each lane. */
  names: ReadonlyMap<string, string>;
  /** The names of the shooters of the hub. */
  known: string[];
  onName: (lane: RangeLane, name: string) => void;
}) {
  const listId = useId();
  if (lanes.length === 0) return null;
  return (
    <fieldset className="hub-range-shooters">
      <legend>{t('hub.range.shooters')}</legend>
      <div className="hub-range-row">
        {lanes.map((lane) => (
          <label key={lane.stationId} className="hub-range-field">
            {t('hub.laneLabel', { lane: lane.lane, name: lane.name })}
            <input
              type="text"
              list={listId}
              autoComplete="off"
              value={names.get(lane.stationId) ?? ''}
              placeholder={t('hub.range.noShooter')}
              aria-label={t('hub.range.shooterOf', { lane: lane.lane, name: lane.name })}
              onChange={(event) => onName(lane, event.target.value)}
            />
          </label>
        ))}
      </div>
      <datalist id={listId}>
        {known.map((name) => (
          <option key={name} value={name} />
        ))}
      </datalist>
    </fieldset>
  );
}
