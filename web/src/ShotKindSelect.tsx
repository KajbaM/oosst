import { t } from './i18n';
import type { ShotKind } from './types';

/** The shot kinds of docs/12 §4, in the order of the selector. */
export const SHOT_KINDS: readonly ShotKind[] = ['match', 'sighter', 'practice', 'calibration'];

/** The catalogue name of a shot kind. */
export const kindName = (kind: ShotKind) => t(`shot.kind.${kind}`);

/**
 * The kind selector of a shot (FR-SES-011). Each change sends the kind
 * change to the station: `shot.set_kind` during a session, or the
 * stored-session route in History. The shown value comes from the station.
 */
export default function ShotKindSelect({
  value,
  onChange,
  disabled = false,
}: {
  value: ShotKind;
  onChange: (kind: ShotKind) => void;
  disabled?: boolean;
}) {
  return (
    <label className="shot-kind-select">
      {t('shot.kind')}
      <select
        aria-label={t('shot.kind')}
        value={value}
        disabled={disabled}
        onChange={(event) => onChange(event.target.value as ShotKind)}
      >
        {SHOT_KINDS.map((kind) => (
          <option key={kind} value={kind}>
            {kindName(kind)}
          </option>
        ))}
      </select>
    </label>
  );
}
