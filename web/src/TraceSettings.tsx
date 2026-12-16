import { useEffect, useState } from 'react';
import { SlidersHorizontal } from 'lucide-react';
import { requestJson } from './api';
import type { TraceSettingsConfig } from './types';
import { t } from './i18n';
import SettingsForm from './SettingsForm';
import SettingsField from './SettingsField';
import { parseSetting, settingField } from './settingFields';
import { defaultAt } from './settingsSchema';
import { boolCodec, useViewSetting } from './viewSettings';
import { useShowsAny } from './uiMode';
import { SETTINGS_FORM_GROUPS } from './settingFields';

/** `trace.outside_hold_ms` in seconds: the schema range and default divided by 1000 (A3). */
const OUTSIDE_MS = settingField('trace.outside_hold_ms');
const OUTSIDE_SECONDS = {
  ...OUTSIDE_MS,
  kind: 'number' as const,
  min: (OUTSIDE_MS.min ?? 0) / 1000,
  max: (OUTSIDE_MS.max ?? 0) / 1000,
  default: Number(OUTSIDE_MS.default) / 1000,
};
const SPIKE_DELAY = settingField('display.spike_delay');

/** The core validator problems of a seconds text, checked in milliseconds. */
function outsideErrors(seconds: string): string[] {
  const parsed = parseSetting(OUTSIDE_MS, String(Math.round(Number(seconds) * 1000)));
  return seconds.trim() === '' || 'errors' in parsed
    ? [t('trace.outsideInvalid', { min: OUTSIDE_SECONDS.min, max: OUTSIDE_SECONDS.max })]
    : [];
}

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
  const anyShown = useShowsAny([
    OUTSIDE_MS.path,
    SPIKE_DELAY.path,
    ...(SETTINGS_FORM_GROUPS.find((group) => group.id === 'recording')?.paths ?? []),
  ]);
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
  /** Applies a valid value that differs from the stored value; an invalid value is not sent. */
  async function save(text: string) {
    const outside_hold_ms = Math.round(Number(text) * 1000);
    if (outsideErrors(text).length > 0 || outside_hold_ms === saved) return;
    setBusy(true);
    setError('');
    try {
      const settings = await requestJson<TraceSettingsConfig>('/api/v1/settings/trace', {
        method: 'PUT',
        body: JSON.stringify({ outside_hold_ms }),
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
    // FR-UI-008: hidden, not removed, so the hidden fields still count.
    <section className="settings-band" hidden={!anyShown}>
      <div className="settings-section-heading">
        <span className="settings-section-icon">
          <SlidersHorizontal size={17} />
        </span>
        <div>
          <h2>{t('trace.traceBehavior')}</h2>
        </div>
      </div>
      <form className="settings-fields" onSubmit={(event) => event.preventDefault()}>
        <SettingsField
          field={OUTSIDE_SECONDS}
          text={seconds}
          label={t('trace.outsideCanvasSeconds')}
          step={0.1}
          errors={saved === null ? [] : outsideErrors(seconds)}
          disabled={busy || saved === null}
          onChange={setSeconds}
          onCommit={(text) => void save(text)}
        />
        <SettingsField
          field={SPIKE_DELAY}
          text={String(spikeDelay)}
          label={t('trace.spikeDelay')}
          onChange={(value) => setSpikeDelay(value === 'true')}
        />
        {saved !== null && (
          <span className="tracking-actions" role="status" aria-label={t('trace.savedTraceSettings')}>
            {t('trace.savedSContinuouslyOutside', { seconds: saved / 1000 })}
          </span>
        )}
      </form>
      <SettingsForm group="recording" />
      {error && (
        <div className="settings-warning" role="alert">
          {error}
        </div>
      )}
    </section>
  );
}
