import { useEffect, useState } from 'react';
import { Mic, MicOff, RefreshCw, Volume2 } from 'lucide-react';
import { requestJson } from './api';

interface AudioInput {
  id: string;
  name: string;
}

interface AudioConfig {
  device_id: string;
  threshold_dbfs: number;
  refractory_ms: number;
  av_offset_ms: number;
}

interface AudioStatus {
  running: boolean;
  config: AudioConfig;
  sample_rate?: number;
  level_dbfs?: number;
  candidates?: number;
  captured_samples?: number;
  dropped_samples?: number;
  error?: string | null;
  last_event?: { accepted: boolean; reason: string } | null;
}

export default function AudioSettings() {
  const [devices, setDevices] = useState<AudioInput[]>([]);
  const [config, setConfig] = useState<AudioConfig | null>(null);
  const [status, setStatus] = useState<AudioStatus | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');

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
        setConfig((config) => (current.running ? current.config : (config ?? current.config)));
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
    };
  }, []);

  async function toggleCapture() {
    if (!config) return;
    setBusy(true);
    setError('');
    try {
      const next = await requestJson<AudioStatus>(
        status?.running ? '/api/v1/audio/stop' : '/api/v1/audio/start',
        {
          method: 'POST',
          ...(status?.running ? {} : { body: JSON.stringify(config) }),
        },
      );
      setStatus(next);
      setConfig(next.config);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : 'Station microphone capture failed.');
    } finally {
      setBusy(false);
    }
  }

  const level = status?.level_dbfs ?? -120;
  const meterWidth = `${Math.max(0, Math.min(100, ((level + 60) / 60) * 100))}%`;
  const thresholdPosition = `${Math.max(0, Math.min(100, (((config?.threshold_dbfs ?? -120) + 60) / 60) * 100))}%`;
  const disabled = Boolean(status?.running || busy || !config);

  return (
    <section className="settings-band audio-settings">
      <div className="settings-section-heading">
        <span className="settings-section-icon">
          <Volume2 size={17} />
        </span>
        <div>
          <span className="eyebrow">STATION INPUT</span>
          <h2>Microphone level</h2>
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
            </option>
          ))}
        </select>
        <button
          className={status?.running ? 'button button-danger' : 'button button-primary'}
          disabled={busy || !config}
          onClick={() => void toggleCapture()}
        >
          {status?.running ? (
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
      <div className="audio-threshold-controls">
        <label>
          Threshold (dBFS)
          <input
            type="range"
            min="-96"
            max="0"
            step="1"
            value={config?.threshold_dbfs ?? -96}
            disabled={disabled}
            onChange={(event) =>
              setConfig((config) =>
                config ? { ...config, threshold_dbfs: Number(event.target.value) } : null,
              )
            }
          />
        </label>
        <output>{config?.threshold_dbfs ?? '--'} dBFS</output>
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
          <span style={{ width: meterWidth }} />
          <i style={{ left: thresholdPosition }} />
        </div>
        <strong>{level <= -119 ? '-inf' : level.toFixed(1)} dBFS</strong>
        <span>{status?.sample_rate ?? 0} Hz · MONO</span>
      </div>
      <div
        className="device-detail-row camera-performance"
        role="status"
        aria-label="Station audio diagnostics"
      >
        <span>{status?.running ? 'CAPTURING' : 'STOPPED'}</span>
        <span>Samples {status?.captured_samples ?? 0}</span>
        <span>Threshold candidates {status?.candidates ?? 0}</span>
        <span>Dropped samples {status?.dropped_samples ?? 0}</span>
        <span>Timing: callback estimate</span>
      </div>
      {status?.last_event && (
        <div className="audio-meter-note" role="status">
          {status.last_event.accepted ? 'SHOT ACCEPTED' : 'TRIGGER REJECTED'} · {status.last_event.reason}
        </div>
      )}
      {(error || status?.error) && (
        <div className="settings-warning" role="alert">
          {error || status?.error}
        </div>
      )}
    </section>
  );
}
