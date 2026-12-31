import { useState, type FormEvent } from 'react';
import { errorMessage, requestJson } from '../api';
import { t } from '../i18n';
import { PIN_PATTERN, pinDigits } from '../pairing';
import type { HubStation } from './hubModel';

/**
 * The PIN form of a lane tile without a token (FR-HUB-003). A text that is
 * not a 6-digit PIN stays in the browser, because each wrong PIN costs one of
 * the few attempts at the station (FR-NET-003).
 */
export default function PairForm({ station, onPaired }: { station: HubStation; onPaired: () => void }) {
  const [pin, setPin] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const submit = (event: FormEvent) => {
    event.preventDefault();
    const digits = pinDigits(pin);
    if (!PIN_PATTERN.test(digits)) {
      setError(t('pair.error.pin'));
      return;
    }
    setBusy(true);
    setError(null);
    requestJson(`/api/v1/hub/stations/${encodeURIComponent(station.station_id)}/pair`, {
      method: 'POST',
      body: JSON.stringify({ pin: digits }),
    })
      .then(() => {
        setPin('');
        onPaired();
      })
      .catch((reason: unknown) => setError(errorMessage(reason)))
      .finally(() => setBusy(false));
  };
  return (
    <form className="hub-pair" onSubmit={submit}>
      <label>
        {t('hub.pinLabel')}
        <input
          inputMode="numeric"
          autoComplete="off"
          value={pin}
          onChange={(event) => setPin(event.target.value)}
          aria-label={t('hub.pinFor', { name: station.name })}
        />
      </label>
      <button type="submit" className="button button-secondary" disabled={busy || !pin.trim()}>
        {t('hub.pair')}
      </button>
      {error && (
        <p className="hub-error" role="alert">
          {error}
        </p>
      )}
    </form>
  );
}
