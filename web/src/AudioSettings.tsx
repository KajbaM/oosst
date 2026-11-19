import { useEffect, useMemo, useRef, useState } from 'react';
import { Mic, MicOff, RefreshCw, RotateCcw, Volume2 } from 'lucide-react';
import { requestJson } from './api';
import { formatDbfs, meterPercent, parseThreshold, thresholdBounds, thresholdHint } from './audioMeter';
import { candidateDots, fireModes, reasonLabel, type SoundEvent } from './audioDetection';
import AudioDetection from './AudioDetectionPanel';
import EnvelopePlot from './EnvelopePlot';
import './AudioSettings.css';
import { EquipmentNote } from './EquipmentProfiles';

interface AudioInput {
  id: string;
  name: string;
  /** The input that belongs to the selected camera (FR-CAP-009). */
  camera_microphone?: boolean;
}

/** Why the station opened this input (FR-CAP-009). */
const INPUT_REASONS: Record<string, string> = {
  selected: 'selected input',
  camera_microphone: 'automatic: the camera microphone',
  no_camera_microphone: 'automatic: no camera microphone found, system default',
  system_default: 'system default',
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

  async function refreshInputs() {
    try {
      setDevices(await requestJson<AudioInput[]>('/api/v1/devices/audio'));
      setError('');
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : 'Could not enumerate station microphones.');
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
        if (active) setError(reason instanceof Error ? reason.message : 'Station audio is unavailable.');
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
      setError(reason instanceof Error ? reason.message : 'Station microphone capture failed.');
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
      setError(reason instanceof Error ? reason.message : 'Could not change the threshold.');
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
      setError(reason instanceof Error ? reason.message : 'Could not reset the peak meter.');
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
      ? `Timing: clock model ±${(residualUs / 1000).toFixed(2)} ms`
      : 'Timing: clock model (no fit yet)';

  return (
    <section className="settings-band audio-settings">
      <div className="settings-section-heading">
        <span className="settings-section-icon">
          <Volume2 size={17} />
        </span>
        <div>
          <span className="eyebrow">STATION INPUT</span>
          <h2>Microphone level</h2>
          <EquipmentNote />
        </div>
        <button className="button button-secondary" onClick={() => void refreshInputs()} disabled={busy}>
          <RefreshCw size={14} /> Refresh
        </button>
      </div>
      <div className="audio-controls-row">
        <label htmlFor="audio-input">Input device</label>
        <select
          id="audio-input"
          value={config?.device_id ?? ''}
          onChange={(event) =>
            setConfig((config) => (config ? { ...config, device_id: event.target.value } : null))
          }
          disabled={disabled}
        >
          {devices.length === 0 && <option value="">No station audio inputs found</option>}
          {devices.map((device) => (
            <option key={device.id} value={device.id}>
              {device.name}
              {device.camera_microphone ? ' · camera microphone' : ''}
            </option>
          ))}
        </select>
        <select
          aria-label="Fire mode"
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
              <MicOff size={15} /> Stop capture
            </>
          ) : (
            <>
              <Mic size={15} /> Start capture
            </>
          )}
        </button>
      </div>
      {(status?.input || reconnecting) && (
        <div className="device-detail-row audio-input-state" role="status" aria-label="Microphone input">
          {reconnecting ? (
            <span>
              Microphone lost: reconnecting
              {status?.link?.retries ? ` (attempt ${status.link.retries + 1})` : ''}…
            </span>
          ) : (
            status?.input && (
              <span>
                Input {status.input.name} · {INPUT_REASONS[status.input.reason] ?? status.input.reason}
              </span>
            )
          )}
        </div>
      )}
      <div className="audio-threshold-controls">
        <div className="audio-threshold-editor">
          <label htmlFor="audio-threshold">Threshold (dBFS)</label>
          <div className="range-editor">
            <input
              id="audio-threshold"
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
              aria-label="Threshold value (dBFS)"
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
              title={`Reset to ${bounds.defaultValue}`}
              aria-label="Reset threshold"
              disabled={thresholdDisabled}
              onClick={() => {
                setThresholdText(null);
                changeThreshold(bounds.defaultValue);
              }}
            >
              Reset
            </button>
          </div>
          <span className="audio-threshold-range">
            {bounds.min} – {bounds.max} · default {bounds.defaultValue}
            {running ? ' · applies live' : ''}
          </span>
        </div>
        <label>
          Refractory (ms)
          <input
            type="number"
            min="50"
            max="5000"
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
        <label>
          A/V offset (ms)
          <input
            type="number"
            min="-200"
            max="200"
            step="0.5"
            value={config?.av_offset_ms ?? ''}
            disabled={disabled}
            onChange={(event) =>
              setConfig((config) => (config ? { ...config, av_offset_ms: Number(event.target.value) } : null))
            }
          />
        </label>
      </div>
      <div className="audio-meter-row" aria-label="Station audio level">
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
              title={`Noise floor ${formatDbfs(noiseFloor)} dBFS`}
              style={{ left: percent(noiseFloor) }}
            />
          )}
          {trigger !== undefined && trigger > threshold + 0.05 && (
            <i
              className="audio-meter-trigger"
              data-testid="audio-trigger-marker"
              title={`Trigger ${formatDbfs(trigger)} dBFS (noise floor + SNR margin)`}
              style={{ left: percent(trigger) }}
            />
          )}
          <i style={{ left: percent(threshold) }} />
        </div>
        <strong>{formatDbfs(level)} dBFS</strong>
        <span>{status?.sample_rate ?? 0} Hz · MONO</span>
      </div>
      <div className="audio-candidate-track" aria-label="Sound candidates">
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
          <span>{bounds.max} dBFS</span>
        </div>
      </div>
      <EnvelopePlot
        running={Boolean(status?.running)}
        levels={{ noiseFloor, threshold, trigger, peakHold }}
        events={status?.recent_events}
        min={bounds.min}
        max={bounds.max}
      />
      <div className="audio-peak-readouts" role="status" aria-label="Audio peak meter">
        <span>
          Peak ({holdSeconds} s) <strong>{formatDbfs(peakHold)}</strong> dBFS
        </span>
        <span>
          Max <strong>{formatDbfs(status?.max_dbfs)}</strong> dBFS
        </span>
        <span>
          Threshold <strong>{formatDbfs(threshold)}</strong> dBFS
        </span>
        <span>
          Noise floor <strong>{formatDbfs(noiseFloor)}</strong> dBFS
        </span>
        <span>
          Trigger <strong>{formatDbfs(trigger)}</strong> dBFS
        </span>
        <button
          className="button button-secondary audio-peak-reset"
          disabled={!running}
          onClick={() => void resetPeak()}
        >
          <RotateCcw size={13} /> Reset peak
        </button>
      </div>
      {running && (
        <div className="audio-threshold-hint" role="status" aria-label="Threshold calibration hint">
          {thresholdHint(peakHold, threshold)}
        </div>
      )}
      <div
        className="device-detail-row camera-performance"
        role="status"
        aria-label="Station audio diagnostics"
      >
        <span>{running ? 'CAPTURING' : 'STOPPED'}</span>
        <span>Samples {status?.captured_samples ?? 0}</span>
        <span>Threshold candidates {status?.candidates ?? 0}</span>
        <span>Dropped samples {status?.dropped_samples ?? 0}</span>
        <span>{timing}</span>
      </div>
      {status?.last_event && (
        <div className="audio-meter-note" role="status">
          {status.last_event.accepted ? 'SHOT ACCEPTED' : 'TRIGGER REJECTED'} · {status.last_event.reason}
        </div>
      )}
      {(status?.recent_events?.length ?? 0) > 1 && (
        <ol className="audio-decisions" aria-label="Recent trigger decisions">
          {status?.recent_events?.map((event, index) => (
            <li key={index} className={event.accepted ? 'accepted' : 'rejected'}>
              <span>{event.accepted ? 'ACCEPTED' : `REJECTED · ${reasonLabel(event.reason_code)}`}</span>
              {typeof event.level_dbfs === 'number' && <span>{event.level_dbfs.toFixed(1)} dBFS</span>}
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
      {(error || status?.error) && (
        <div className="settings-warning" role="alert">
          {error || status?.error}
        </div>
      )}
    </section>
  );
}
