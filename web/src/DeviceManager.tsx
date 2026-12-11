import { useCallback, useEffect, useState } from 'react';
import { Cpu, RefreshCw } from 'lucide-react';
import { errorMessage, requestJson } from './api';
import { t } from './i18n';
import { transportLabel } from './platform';

/** One source of `GET /api/v1/devices/sources` (docs/18 §2, FR-EXT-002). */
export interface SourceListing {
  kind: string;
  devices: { id: string; name: string; transport: string; available: boolean; capabilities: string[] }[];
  devices_error: string | null;
  status: { connected: boolean; battery_pct: number | null; signal_pct: number | null; errors: string[] };
  controls: { device_id: string; key: string; name: string; current: unknown }[];
  controls_error: string | null;
  streams: { device_id: string | null; kind: { id: string }; rate_hz: number | null }[];
}

/** Time between two reads of the sources while the section shows. */
const REFRESH_MS = 5000;

const kindLabel = (kind: string) =>
  kind === 'camera' || kind === 'audio' || kind === 'simulator' ? t(`devices.kind.${kind}`) : kind;

/**
 * Settings → Devices (FR-EXT-006, docs/18 §7): every input of the station
 * as one device card with its status, battery and signal, its devices,
 * its streams and its controls. The camera, the microphone, the simulator
 * and later sensors use the same card; the card shows only what the source
 * adapter reports.
 */
export default function DeviceManager() {
  const [sources, setSources] = useState<SourceListing[] | null>(null);
  const [error, setError] = useState('');

  const load = useCallback(async () => {
    try {
      setSources(await requestJson<SourceListing[]>('/api/v1/devices/sources'));
      setError('');
    } catch (reason) {
      setError(t('devices.loadError', { message: errorMessage(reason) }));
    }
  }, []);

  useEffect(() => {
    void load();
    const timer = window.setInterval(() => void load(), REFRESH_MS);
    return () => window.clearInterval(timer);
  }, [load]);

  return (
    <section className="settings-band" aria-labelledby="devices-title">
      <div className="settings-section-heading">
        <span className="settings-section-icon">
          <Cpu size={17} />
        </span>
        <div>
          <span className="eyebrow">{t('devices.eyebrow')}</span>
          <h2 id="devices-title">{t('devices.title')}</h2>
        </div>
        <button type="button" className="button button-secondary" onClick={() => void load()}>
          <RefreshCw size={15} /> {t('devices.refresh')}
        </button>
      </div>
      {error && (
        <div className="settings-warning" role="alert">
          {error}
        </div>
      )}
      <div className="device-cards">
        {(sources ?? []).map((source) => (
          <article
            key={source.kind}
            className="device-card"
            data-source-kind={source.kind}
            aria-label={kindLabel(source.kind)}
          >
            <header>
              <h3>{kindLabel(source.kind)}</h3>
              <span className="device-state" data-connected={source.status.connected}>
                {t(source.status.connected ? 'devices.connected' : 'devices.notConnected')}
              </span>
            </header>
            {(source.status.battery_pct != null || source.status.signal_pct != null) && (
              <p className="device-meters">
                {source.status.battery_pct != null &&
                  t('devices.battery', { pct: Math.round(source.status.battery_pct) })}{' '}
                {source.status.signal_pct != null &&
                  t('devices.signal', { pct: Math.round(source.status.signal_pct) })}
              </p>
            )}
            {[...source.status.errors, source.devices_error, source.controls_error]
              .filter((message): message is string => Boolean(message))
              .map((message) => (
                <p key={message} className="settings-warning" role="alert">
                  {message}
                </p>
              ))}
            <ul className="device-list" aria-label={t('devices.devices')}>
              {source.devices.length === 0 && <li>{t('devices.none')}</li>}
              {source.devices.map((device) => (
                <li key={device.id} data-device-id={device.id} data-available={device.available}>
                  <strong>{device.name}</strong>{' '}
                  {t(device.available ? 'devices.available' : 'devices.unavailable', {
                    transport: transportLabel(device.transport),
                  })}
                </li>
              ))}
            </ul>
            <ul className="device-list" aria-label={t('devices.streams')}>
              {source.streams.map((stream) => (
                <li key={`${stream.device_id ?? ''}-${stream.kind.id}`} data-stream-kind={stream.kind.id}>
                  {stream.rate_hz != null
                    ? t('devices.streamRate', { kind: stream.kind.id, rate: Math.round(stream.rate_hz) })
                    : t('devices.streamIrregular', { kind: stream.kind.id })}
                </li>
              ))}
            </ul>
            <p className="device-controls">{t('devices.controls', { count: source.controls.length })}</p>
          </article>
        ))}
      </div>
    </section>
  );
}
