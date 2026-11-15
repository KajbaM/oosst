import { useEffect, useState } from 'react';
import { Crosshair, Link2 } from 'lucide-react';
import { t } from './i18n';
import { PIN_PATTERN, completePairing, oneTimeToken, storedClientName, type PairedRole } from './pairing';
import './NetworkSettings.css';

/**
 * The `/pair` page of a remote browser (FR-NET-003, docs/13 §7.4). The user
 * enters the PIN that the owner sees, or opens the QR URL with its one-time
 * token. The station fixes the role. The page keeps the client token
 * (`oosst.v1.client_token`) and then links to the station UI.
 */
export default function PairPage() {
  const [token] = useState(() => oneTimeToken(window.location.hash));
  // The one-time token leaves the address bar and the browser history.
  useEffect(() => {
    if (window.location.hash) window.history.replaceState(null, '', window.location.pathname);
  }, []);
  const [reason] = useState(() => new URLSearchParams(window.location.search).get('reason'));
  const [pin, setPin] = useState('');
  const [name, setName] = useState(storedClientName);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [role, setRole] = useState<PairedRole | null>(null);

  async function submit(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setError('');
    if (!token && !PIN_PATTERN.test(pin)) {
      setError(t('pair.error.pin'));
      return;
    }
    setBusy(true);
    try {
      setRole((await completePairing({ pin, token, name })).role);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
    }
  }

  return (
    <main className="pair-page">
      <form className="pair-card" onSubmit={(event) => void submit(event)} aria-label={t('pair.title')}>
        <span className="wordmark-mark">
          <Crosshair size={19} strokeWidth={2.2} />
        </span>
        <h1>{t('pair.title')}</h1>
        {role ? (
          <>
            <p role="status">{t('pair.done', { role })}</p>
            <a className="button button-primary" href="/">
              <Link2 size={15} /> {t('pair.open')}
            </a>
          </>
        ) : (
          <>
            {(reason === 'unauthorized' || reason === 'revoked') && (
              <p className="pair-reason">{t(`pair.reason.${reason}`)}</p>
            )}
            <p>{token ? t('pair.introToken') : t('pair.introPin')}</p>
            {!token && (
              <label>
                {t('pair.pin')}
                <input
                  aria-label={t('pair.pin')}
                  inputMode="numeric"
                  autoComplete="one-time-code"
                  maxLength={6}
                  value={pin}
                  onChange={(event) => setPin(event.target.value.trim())}
                />
              </label>
            )}
            <label>
              {t('pair.name')}
              <input
                aria-label={t('pair.name')}
                maxLength={64}
                value={name}
                onChange={(event) => setName(event.target.value)}
              />
            </label>
            {error && <p role="alert">{error}</p>}
            <button className="button button-primary" type="submit" disabled={busy}>
              {t('pair.submit')}
            </button>
          </>
        )}
      </form>
    </main>
  );
}
