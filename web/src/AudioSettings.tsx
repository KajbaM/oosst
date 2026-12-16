import { useEffect, useMemo, useRef, useState } from 'react';
import { Mic, MicOff, RefreshCw, RotateCcw, Volume2 } from 'lucide-react';
import { requestJson } from './api';
import { formatDbfs, meterPercent, parseThreshold, thresholdBounds, thresholdHint } from './audioMeter';
import { candidateDots, fireModes, reasonLabel, type SoundEvent } from './audioDetection';
import AudioDetection from './AudioDetectionPanel';
import EnvelopePlot from './EnvelopePlot';
import './AudioSettings.css';
import { EquipmentNote } from './EquipmentProfiles';
import { t } from './i18n';
import SettingsForm from './SettingsForm';
import { boundsAt } from './settingsSchema';
import { useHiddenSettings } from './uiMode';

interface AudioInput {
  id: string;
  name: string;
  /** The input that belongs to the selected camera (FR-CAP-009). */
  camera_microphone?: boolean;
}

/** Why the station opened this input (FR-CAP-009). */
const INPUT_REASONS: Record<string, string> = {
  selected: t('audio.selectedInput'),
  camera_microphone: t('audio.automaticCameraMicrophone'),
  no_camera_microphone: t('audio.automaticNoCameraMicrophone'),
  system_default: t('audio.systemDefault'),
};

interface AudioConfig {
  device_id: string;
  threshold_dbfs: number;
  refractory_ms: number;
  av_offset_ms: number;
  fire_mode?: string;
}

interface AudioStatus {
  running: boolean;
  config: AudioConfig;
  sample_rate?: number;
  /** The stereo-to-mono step (docs/09 §2). */
  input_channels?: number;
  channel_mode?: 'max' | 'mix';
  selected_channel?: number;
  level_dbfs?: number;
  peak_hold_dbfs?: number;
  peak_hold_window_ms?: number;
  max_dbfs?: number;
  candidates?: number;
  captured_samples?: number;
  dropped_samples?: number;
  error?: string | null;
  last_event?: SoundEvent | null;
  recent_events?: SoundEvent[];
  noise_floor_dbfs?: number | null;
  trigger_dbfs?: number | null;
  clock?: { residual_rms_us?: number | null; drift_ppm?: number | null };
  training_shots?: Record<string, number>;
  fingerprints?: Record<string, { shots: number } | null>;
  /** The opened input and why (FR-CAP-009). */
  input?: { id: string; name: string; reason: string } | null;
  /** Connection state (FR-CAP-008). */
  link?: { status: 'idle' | 'connected' | 'lost'; retries: number; last_error: string | null };
}

/** Delay before a live threshold edit is sent, so a slider drag sends one request. */
const LIVE_THRESHOLD_DEBOUNCE_MS = 120;

/** Range of the refractory time, from the settings schema (A3). */
const REFRACTORY_BOUNDS = boundsAt('audio.refractory_ms');
/** Range of the A/V offset: the schema key is in µs, the field shows ms. */
const AV_OFFSET_MS_BOUNDS = (({ min, max }) => ({ min: min / 1000, max: max / 1000 }))(
  boundsAt('av_offset_us'),
);

export default function AudioSettings() {
  const bounds = useMemo(thresholdBounds, []);
  const [devices, setDevices] = useState<AudioInput[]>([]);
  const [config, setConfig] = useState<AudioConfig | null>(null);
  const [status, setStatus] = useState<AudioStatus | null>(null);
  const [thresholdText, setThresholdText] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  // A live threshold edit that the station has not confirmed yet; polls must
  // not move the slider back while it is pending.
  const pendingThreshold = useRef<number | null>(null);
  const liveTimer = useRef<number | undefined>(undefined);
  // Set when a detection change (for example a preset) moved the stored
  // threshold, so the next poll replaces the local copy.
  const reloadConfig = useRef(false);
  const modes = useMemo(fireModes, []);
  // FR-UI-008: the simple mode hides the refractory time and the A/V offset.
  const shows = useHiddenSettings(
    ['audio.refractory_ms', 'av_offset_us'],
    config && {
      audio: { refractory_ms: config.refractory_ms },
      av_offset_us: Math.round(config.av_offset_ms * 1000),
    },
  );

  async function refreshInputs() {
    try {
      setDevices(await requestJson<AudioInput[]>('/api/v1/devices/audio'));
      setError('');
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : t('audio.couldNotEnumerateStation'));
    }
  }

  useEffect(() => {
    void refreshInputs();
    let active = true;
    let timer: number | undefined;
    async function poll() {
      try {
        const current = await requestJson<AudioStatus>('/api/v1/audio');
        if (!active) return;
        setStatus(current);
        setConfig((config) => {
          if (reloadConfig.current) {
            reloadConfig.current = false;
            return { ...current.config, device_id: config?.device_id ?? current.config.device_id };
          }
          if (!current.running) return config ?? current.config;
          const pending = pendingThreshold.current;
          return pending === null ? current.config : { ...current.config, threshold_dbfs: pending };
        });
      } catch (reason) {
        if (active) setError(reason instanceof Error ? reason.message : t('audio.stationAudioUnavailable'));
      } finally {
        if (active) timer = window.setTimeout(() => void poll(), 150);
      }
    }
    void poll();
    return () => {
      active = false;
      window.clearTimeout(timer);
      window.clearTimeout(liveTimer.current);
    };
  }, []);

  async function toggleCapture() {
    if (!config) return;
    // A lost input is still wanted: the station reconnects it until a stop.
    const capturing = Boolean(status?.running || status?.link?.status === 'lost');
    setBusy(true);
    setError('');
    try {
      const next = await requestJson<AudioStatus>(capturing ? '/api/v1/audio/stop' : '/api/v1/audio/start', {
        method: 'POST',
        ...(capturing ? {} : { body: JSON.stringify(config) }),
      });
      setStatus(next);
      setConfig(next.config);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : t('audio.stationMicrophoneCaptureFailed'));
    } finally {
      setBusy(false);
    }
  }

  async function sendLiveThreshold(value: number) {
    try {
      const next = await requestJson<AudioStatus>('/api/v1/audio/threshold', {
        method: 'PUT',
        body: JSON.stringify({ threshold_dbfs: value }),
      });
      setStatus(next);
      setError('');
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : t('audio.couldNotChangeThreshold'));
    } finally {
      if (pendingThreshold.current === value) pendingThreshold.current = null;
    }
  }

  function changeThreshold(value: number) {
    setConfig((config) => (config ? { ...config, threshold_dbfs: value } : null));
    if (!status?.running) return;
    pendingThreshold.current = value;
    window.clearTimeout(liveTimer.current);
    liveTimer.current = window.setTimeout(() => void sendLiveThreshold(value), LIVE_THRESHOLD_DEBOUNCE_MS);
  }

  async function resetPeak() {
    try {
      setStatus(await requestJson<AudioStatus>('/api/v1/audio/peak/reset', { method: 'POST' }));
      setError('');
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : t('audio.couldNotResetPeak'));
    }
  }

  const reconnecting = status?.link?.status === 'lost';
  const running = Boolean(status?.running || reconnecting);
  const threshold = config?.threshold_dbfs ?? bounds.defaultValue;
  const level = status?.level_dbfs;
  const peakHold = status?.peak_hold_dbfs;
  const holdSeconds = ((status?.peak_hold_window_ms ?? 1500) / 1000).toFixed(1);
  const percent = (dbfs: number | undefined) => `${meterPercent(dbfs, bounds.min, bounds.max)}%`;
  // Device, refractory and offset need a restart; the threshold changes live.
  const disabled = Boolean(running || busy || !config);
  const thresholdDisabled = busy || !config;
  const peakVisible = peakHold !== undefined && meterPercent(peakHold, bounds.min, bounds.max) > 0;
  const noiseFloor = status?.noise_floor_dbfs ?? undefined;
  const trigger = status?.trigger_dbfs ?? undefined;
  const dots = candidateDots(status?.recent_events, bounds.min, bounds.max);
  const residualUs = status?.clock?.residual_rms_us;
  const timing =
    typeof residualUs === 'number'
      ? t('audio.timingClockModelMs', { ms: (residualUs / 1000).toFixed(2) })
      : t('audio.timingClockModelNo');

  return (
    <section className="settings-band audio-settings">
      <div className="settings-section-heading">
        <span className="settings-section-icon">
          <Volume2 size={17} />
        </span>
        <div>
          <h2>{t('audio.microphoneLevel')}</h2>
          <EquipmentNote />
        </div>
        <button className="button button-secondary" onClick={() => void refreshInputs()} disabled={busy}>
          <RefreshCw size={14} /> {t('audio.refresh')}
        </button>
      </div>
      <div className="audio-controls-row">
        <label htmlFor="audio-input">{t('audio.inputDevice')}</label>
        <select
          id="audio-input"
          className="settings-control"
          data-setting-key="audio.device_id"
          value={config?.device_id ?? ''}
          onChange={(event) =>
            setConfig((config) => (config ? { ...config, device_id: event.target.value } : null))
          }
          disabled={disabled}
        >
          {devices.length === 0 && <option value="">{t('audio.noStationAudioInputs')}</option>}
          {devices.map((device) => (
            <option key={device.id} value={device.id}>
              {device.name}
              {device.camera_microphone ? t('audio.cameraMicrophone') : ''}
            </option>
          ))}
        </select>
        <select
          className="settings-control"
          aria-label={t('audio.fireMode')}
          value={config?.fire_mode ?? modes[0]}
          onChange={(event) =>
            setConfig((config) => (config ? { ...config, fire_mode: event.target.value } : null))
          }
          disabled={disabled}
        >
          {modes.map((mode) => (
            <option key={mode} value={mode}>
              {mode}
            </option>
          ))}
        </select>
        <button
          className={running ? 'button button-danger' : 'button button-primary'}
          disabled={busy || !config}
          onClick={() => void toggleCapture()}
        >
          {running ? (
            <>
              <MicOff size={15} /> {t('audio.stopCapture')}
            </>
          ) : (
            <>
              <Mic size={15} /> {t('audio.startCapture')}
            </>
          )}
        </button>
      </div>
      {(status?.input || reconnecting) && (
        <div
          className="device-detail-row audio-input-state"
          role="status"
          aria-label={t('audio.microphoneInput')}
        >
          {reconnecting ? (
            <span>
              {t('audio.microphoneLostReconnecting')}
              {status?.link?.retries ? t('audio.attempt', { attempt: status.link.retries + 1 }) : ''}…
            </span>
          ) : (
            status?.input && (
              <span>
                {t('audio.input', {
                  name: status.input.name,
                  reason: INPUT_REASONS[status.input.reason] ?? status.input.reason,
                })}
              </span>
            )
          )}
        </div>
      )}
      <div className="audio-threshold-controls">
        <div className="audio-threshold-editor">
          <label htmlFor="audio-threshold">{t('audio.thresholdDbfs')}</label>
          <div className="range-editor">
            <input
              id="audio-threshold"
              data-setting-key="audio.abs_threshold_db"
              type="range"
              min={bounds.min}
              max={bounds.max}
              step="1"
              value={threshold}
              disabled={thresholdDisabled}
              onChange={(event) => {
                setThresholdText(null);
                changeThreshold(Number(event.target.value));
              }}
            />
            <input
              className="numeric-control"
              type="number"
              aria-label={t('audio.thresholdValueDbfs')}
              min={bounds.min}
              max={bounds.max}
              step="0.5"
              value={thresholdText ?? String(threshold)}
              disabled={thresholdDisabled}
              onChange={(event) => {
                setThresholdText(event.target.value);
                const value = parseThreshold(event.target.value, bounds);
                if (value !== null) changeThreshold(value);
              }}
              onBlur={() => setThresholdText(null)}
            />
            <button
              className="reset-control"
              title={t('audio.resetToDefault', { defaultValue: bounds.defaultValue })}
              aria-label={t('audio.resetThreshold')}
              disabled={thresholdDisabled}
              onClick={() => {
                setThresholdText(null);
                changeThreshold(bounds.defaultValue);
              }}
            >
              {t('audio.reset')}
            </button>
          </div>
          <span className="audio-threshold-range">
            {bounds.min} – {bounds.max} {t('audio.default')} {bounds.defaultValue}
            {running ? t('audio.appliesLive') : ''}
          </span>
        </div>
        <label hidden={!shows('audio.refractory_ms')}>
          {t('audio.refractoryMs')}
          <input
            className="settings-control"
            data-setting-key="audio.refractory_ms"
            type="number"
            min={REFRACTORY_BOUNDS.min}
            max={REFRACTORY_BOUNDS.max}
            step="50"
            value={config?.refractory_ms ?? ''}
            disabled={disabled}
            onChange={(event) =>
              setConfig((config) =>
                config ? { ...config, refractory_ms: Number(event.target.value) } : null,
              )
            }
          />
        </label>
        <label hidden={!shows('av_offset_us')}>
          {t('audio.vOffsetMs')}
          <input
            className="settings-control"
            data-setting-key="av_offset_us"
            type="number"
            min={AV_OFFSET_MS_BOUNDS.min}
            max={AV_OFFSET_MS_BOUNDS.max}
            step="0.5"
            value={config?.av_offset_ms ?? ''}
            disabled={disabled}
            onChange={(event) =>
              setConfig((config) => (config ? { ...config, av_offset_ms: Number(event.target.value) } : null))
            }
          />
        </label>
      </div>
      <div className="audio-meter-row" aria-label={t('audio.stationAudioLevel')}>
        <div className="audio-meter-track">
          <span style={{ width: percent(level) }} />
          {peakVisible && (
            <b
              className="audio-meter-hold"
              data-testid="audio-peak-hold-marker"
              style={{ left: percent(peakHold) }}
            />
          )}
          {noiseFloor !== undefined && meterPercent(noiseFloor, bounds.min, bounds.max) > 0 && (
            <b
              className="audio-meter-floor"
              data-testid="audio-noise-floor-marker"
              title={t('audio.noiseFloorDbfs', { formatDbfs: formatDbfs(noiseFloor) })}
              style={{ left: percent(noiseFloor) }}
            />
          )}
          {trigger !== undefined && trigger > threshold + 0.05 && (
            <i
              className="audio-meter-trigger"
              data-testid="audio-trigger-marker"
              title={t('audio.triggerDbfsNoiseFloor', { formatDbfs: formatDbfs(trigger) })}
              style={{ left: percent(trigger) }}
            />
          )}
          <i style={{ left: percent(threshold) }} />
        </div>
        <strong>{t('unit.dbfsValue', { value: formatDbfs(level) })}</strong>
        <span>{t('audio.hzMono', { rate: status?.sample_rate ?? 0 })}</span>
        {status?.running && (status.input_channels ?? 1) > 1 && (
          <span data-testid="audio-channel-choice">
            {status.channel_mode === 'mix'
              ? t('audio.channelsMixed', { channels: status.input_channels ?? 2 })
              : t('audio.channelLouder', { channel: (status.selected_channel ?? 0) + 1 })}
          </span>
        )}
      </div>
      <div className="audio-candidate-track" aria-label={t('audio.soundCandidates')}>
        {dots.map((dot) => (
          <span
            key={dot.key}
            className={dot.accepted ? 'audio-candidate accepted' : 'audio-candidate rejected'}
            data-testid="audio-candidate-dot"
            title={dot.title}
            aria-label={dot.title}
            style={{ left: `${dot.left}%` }}
          />
        ))}
      </div>
      <div className="audio-meter-scale" aria-hidden="true">
        <div>
          <span>{bounds.min}</span>
          <span>{t('unit.dbfsValue', { value: bounds.max })}</span>
        </div>
      </div>
      <EnvelopePlot
        running={Boolean(status?.running)}
        levels={{ noiseFloor, threshold, trigger, peakHold }}
        events={status?.recent_events}
        min={bounds.min}
        max={bounds.max}
      />
      <div className="audio-peak-readouts" role="status" aria-label={t('audio.audioPeakMeter')}>
        <span>
          {t('audio.peak')}
          {holdSeconds} {t('audio.s')} <strong>{formatDbfs(peakHold)}</strong> {t('unit.dbfs')}
        </span>
        <span>
          {t('audio.max')} <strong>{formatDbfs(status?.max_dbfs)}</strong> {t('unit.dbfs')}
        </span>
        <span>
          {t('audio.envelope.threshold')} <strong>{formatDbfs(threshold)}</strong> {t('unit.dbfs')}
        </span>
        <span>
          {t('audio.envelope.noiseFloor')} <strong>{formatDbfs(noiseFloor)}</strong> {t('unit.dbfs')}
        </span>
        <span>
          {t('audio.envelope.trigger')} <strong>{formatDbfs(trigger)}</strong> {t('unit.dbfs')}
        </span>
        <button
          className="button button-secondary audio-peak-reset"
          disabled={!running}
          onClick={() => void resetPeak()}
        >
          <RotateCcw size={13} /> {t('audio.resetPeak')}
        </button>
      </div>
      {running && (
        <div className="audio-threshold-hint" role="status" aria-label={t('audio.thresholdCalibrationHint')}>
          {thresholdHint(peakHold, threshold)}
        </div>
      )}
      <div
        className="device-detail-row camera-performance"
        role="status"
        aria-label={t('audio.stationAudioDiagnostics')}
      >
        <span>{running ? t('audio.capturing') : t('audio.stopped')}</span>
        <span>{t('audio.samples', { count: status?.captured_samples ?? 0 })}</span>
        <span>{t('audio.thresholdCandidates', { count: status?.candidates ?? 0 })}</span>
        <span>{t('audio.droppedSamples', { count: status?.dropped_samples ?? 0 })}</span>
        <span>{timing}</span>
      </div>
      {status?.last_event && (
        <div className="audio-meter-note" role="status">
          {status.last_event.accepted ? t('audio.shotAccepted') : t('audio.triggerRejected')} ·{' '}
          {status.last_event.reason}
        </div>
      )}
      {(status?.recent_events?.length ?? 0) > 1 && (
        <ol className="audio-decisions" aria-label={t('audio.recentTriggerDecisions')}>
          {status?.recent_events?.map((event, index) => (
            <li key={index} className={event.accepted ? 'accepted' : 'rejected'}>
              <span>
                {event.accepted
                  ? t('audio.accepted')
                  : t('audio.rejected', { reasonLabel: reasonLabel(event.reason_code) })}
              </span>
              {typeof event.level_dbfs === 'number' && (
                <span>{t('unit.dbfsValue', { value: event.level_dbfs.toFixed(1) })}</span>
              )}
              <span>{event.reason}</span>
            </li>
          ))}
        </ol>
      )}
      <AudioDetection
        fireMode={status?.running ? (status.config.fire_mode ?? modes[0]) : (config?.fire_mode ?? modes[0])}
        trainingShots={status?.training_shots ?? {}}
        fingerprints={status?.fingerprints ?? {}}
        onChanged={() => {
          reloadConfig.current = true;
        }}
      />
      <SettingsForm group="audioInput" />
      {(error || status?.error) && (
        <div className="settings-warning" role="alert">
          {error || status?.error}
        </div>
      )}
    </section>
  );
}
