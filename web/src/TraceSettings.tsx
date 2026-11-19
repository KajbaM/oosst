import { useEffect, useState } from 'react';
import { Save, SlidersHorizontal } from 'lucide-react';
import { requestJson } from './api';
import type { TraceSettingsConfig } from './types';
import { t } from './i18n';
import SettingsForm from './SettingsForm';
import { defaultAt } from './settingsSchema';
import { boolCodec, useViewSetting } from './viewSettings';

export default function TraceSettings() {
  const [seconds, setSeconds] = useState('');
  const [saved, setSaved] = useState<number | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  // FR-DET-009: the spike delay of this browser (`oosst.v1.view.live.spike_delay`).
  const [spikeDelay, setSpikeDelay] = useViewSetting(
    'live',
    'spike_delay',
    boolCodec,
    defaultAt<boolean>('display.spike_delay'),
  );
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
        if (active) setError(reason instanceof Error ? reason.message : t('trace.traceSettingsUnavailable'));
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
      setError(reason instanceof Error ? reason.message : t('trace.couldNotSaveTrace'));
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
          <span className="eyebrow">{t('trace.traceRestart')}</span>
          <h2>{t('trace.traceBehavior')}</h2>
        </div>
      </div>
      <form className="trace-settings-row" onSubmit={(event) => void save(event)}>
        <label htmlFor="trace-outside-seconds">{t('trace.outsideCanvasSeconds')}</label>
        <input
          id="trace-outside-seconds"
          data-setting-key="trace.outside_hold_ms"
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
          <Save size={15} /> {t('trace.applyTraceSettings')}
        </button>
        {saved !== null && (
          <span role="status" aria-label={t('trace.savedTraceSettings')}>
            {t('trace.savedSContinuouslyOutside', { seconds: saved / 1000 })}
          </span>
        )}
      </form>
      <label className="trace-settings-row">
        <input
          type="checkbox"
          data-setting-key="display.spike_delay"
          checked={spikeDelay}
          onChange={(event) => setSpikeDelay(event.target.checked)}
        />
        {t('trace.spikeDelay')}
      </label>
      <SettingsForm group="recording" />
      {error && (
        <div className="settings-warning" role="alert">
          {error}
        </div>
      )}
    </section>
  );
}
