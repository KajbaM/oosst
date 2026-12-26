import { useEffect, useState } from 'react';
import { Crosshair } from 'lucide-react';
import { storageAvailable } from './browserStorage';
import { t } from './i18n';
import PairPage from './PairPage';
import {
  ClaimError,
  browser,
  claimOwner,
  claimStatus,
  oneTimeToken,
  storedClientName,
  type ClaimStatus,
} from './pairing';
import './NetworkSettings.css';

/**
 * "Set up this station" (FR-NET-003, docs/17 §2, docs/13 §7.4). A headless
 * station has no local browser. While its owner claim is open, the first
 * device that continues becomes the owner. The page keeps the client token
 * as the pairing page does and then opens the station UI.
 */
export function ClaimPage({ onClosed }: { onClosed: () => void }) {
  const [name, setName] = useState(storedClientName);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');

  async function submit(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setError('');
    setBusy(true);
    try {
      await claimOwner({ name });
      browser.assign('/');
    } catch (reason) {
      // Another device was first: show the normal pairing page.
      if (reason instanceof ClaimError && reason.closed) onClosed();
      else setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
    }
  }

  return (
    <main className="pair-page">
      <form className="pair-card" onSubmit={(event) => void submit(event)} aria-label={t('claim.title')}>
        <span className="wordmark-mark">
          <Crosshair size={19} strokeWidth={2.2} />
        </span>
        <h1>{t('claim.title')}</h1>
        <p>{t('claim.intro')}</p>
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
          {t('claim.submit')}
        </button>
      </form>
    </main>
  );
}

/**
 * A browser that blocks site data loses the key of the pairing at the next
 * page. The page then sends no request, because a claim or a PIN works only
 * one time (FR-UI-014).
 */
function StorageBlocked() {
  return (
    <main className="pair-page">
      <section className="pair-card" aria-label={t('pair.storage.title')}>
        <span className="wordmark-mark">
          <Crosshair size={19} strokeWidth={2.2} />
        </span>
        <h1>{t('pair.storage.title')}</h1>
        <p role="alert">{t('pair.storage.text')}</p>
        <button className="button button-primary" onClick={() => window.location.reload()}>
          {t('pair.storage.reload')}
        </button>
      </section>
    </main>
  );
}

/**
 * The `/pair` route. A headless station with an open owner claim shows
 * "Set up this station". Else, and for the QR URL of a pairing, it shows the
 * pairing page.
 */
export default function PairEntry() {
  const [canStore] = useState(storageAvailable);
  const [claim, setClaim] = useState<ClaimStatus | null>(() =>
    oneTimeToken(window.location.hash) ? { open: false, closes_in_s: null } : null,
  );
  useEffect(() => {
    if (claim !== null || !canStore) return;
    let active = true;
    void claimStatus().then((status) => {
      if (active) setClaim(status);
    });
    return () => {
      active = false;
    };
  }, [claim, canStore]);
  if (!canStore) return <StorageBlocked />;
  if (claim === null) return null;
  if (claim.open) return <ClaimPage onClosed={() => setClaim({ open: false, closes_in_s: null })} />;
  return <PairPage />;
}
