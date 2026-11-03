import { useEffect, useState } from 'react';
import { Save, SlidersHorizontal } from 'lucide-react';
import { requestJson } from './api';
import type { TraceSettingsConfig } from './types';

export default function TraceSettings() {
  const [seconds, setSeconds] = useState('');
  const [saved, setSaved] = useState<number | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  useEffect(() => {
    let active = true;
    void requestJson<TraceSettingsConfig>('/api/v1/settings/trace')
      .then((settings) => {
        if (active) {
          setSeconds(String(settings.outside_hold_ms / 1000));
          setSaved(settings.outside_hold_ms);
        }
      })
      .catch((reason: unknown) => {
        if (active) setError(reason instanceof Error ? reason.message : 'Trace settings unavailable');
      });
    return () => {
      active = false;
    };
  }, []);
  async function save(event: React.FormEvent) {
    event.preventDefault();
    setBusy(true);
    setError('');
    try {
      const settings = await requestJson<TraceSettingsConfig>('/api/v1/settings/trace', {
        method: 'PUT',
        body: JSON.stringify({ outside_hold_ms: Math.round(Number(seconds) * 1000) }),
      });
      setSeconds(String(settings.outside_hold_ms / 1000));
      setSaved(settings.outside_hold_ms);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : 'Could not save trace settings');
    } finally {
      setBusy(false);
    }
  }
  return (
    <section className="settings-band">
      <div className="settings-section-heading">
        <span className="settings-section-icon">
          <SlidersHorizontal size={17} />
        </span>
        <div>
          <span className="eyebrow">TRACE RESTART</span>
          <h2>Trace behavior</h2>
        </div>
      </div>
      <form className="trace-settings-row" onSubmit={(event) => void save(event)}>
        <label htmlFor="trace-outside-seconds">Outside canvas (seconds)</label>
        <input
          id="trace-outside-seconds"
          type="number"
          min="0.1"
          max="10"
          step="0.1"
          required
          value={seconds}
          disabled={busy || saved === null}
          onChange={(event) => setSeconds(event.target.value)}
        />
        <button className="button button-secondary" type="submit" disabled={busy || saved === null}>
          <Save size={15} /> Apply trace settings
        </button>
        {saved !== null && (
          <span role="status" aria-label="Saved trace settings">
            Saved: {saved / 1000} s continuously outside
          </span>
        )}
      </form>
      {error && (
        <div className="settings-warning" role="alert">
          {error}
        </div>
      )}
    </section>
  );
}
