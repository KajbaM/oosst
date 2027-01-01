import { useState } from 'react';
import { errorMessage, requestDelete, stationFetch, RequestError } from '../api';
import type { SourceListing } from '../DeviceManager';
import { t, tCount } from '../i18n';
import { transportLabel } from '../platform';
import { sensorKind, sensorLabel } from './sensorKinds';
import './sensors.css';

/** `sensor` of an entry of `GET /api/v1/devices/sources` (docs/17 §4.1). */
export interface SensorState {
  selected: boolean;
  /** `source` of the live frames; `null` for a sensor that is not selected. */
  number: number | null;
  firmware: string | null;
  losses: number;
  clock: { quality: 'fine' | 'medium' | 'coarse'; offset_known: boolean; residual_us: number | null } | null;
  /** The counts of a physiological kind are `null` for a client that is not the owner. */
  streams: {
    kind: string;
    lost: number | null;
    refused: number | null;
    dropped_samples: number | null;
    measured_rate_hz: number | null;
  }[];
}

async function changeSelection(id: string, selected: boolean): Promise<void> {
  const path = `/api/v1/devices/sensors/${encodeURIComponent(id)}`;
  if (!selected) return requestDelete(path);
  const response = await stationFetch(path, { method: 'PUT' });
  if (!response.ok) throw new RequestError(await response.text());
}

/** The name of a kind: its first quantity, or both of an IMU. */
function kindName(id: string): string {
  const units = new Set(
    (sensorKind(id)?.channels ?? []).filter((c) => c.tags.includes('plot')).map((c) => c.unit),
  );
  return units.size ? [...units].map((unit) => sensorLabel(id, unit)).join(', ') : id;
}

/**
 * The card of an external sensor (FR-SEN-002, FR-SEN-006): the connection,
 * the battery, the signal, the rate and the lost samples of each stream, and
 * the clock quality. The owner selects the sensor or forgets it here.
 */
export default function SensorCard({
  source,
  canSelect,
  onChanged,
}: {
  source: SourceListing;
  canSelect: boolean;
  onChanged: () => Promise<void>;
}) {
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState('');
  const device = source.devices[0];
  const { sensor, status } = source;
  const errors = [...status.errors, source.devices_error, failed].filter(Boolean);
  const change = async (id: string, selected: boolean) => {
    setBusy(true);
    setFailed('');
    try {
      await changeSelection(id, selected);
      await onChanged();
    } catch (reason) {
      setFailed(errorMessage(reason));
    } finally {
      setBusy(false);
    }
  };
  const state = !sensor?.selected
    ? 'sensor.notSelected'
    : status.connected
      ? 'devices.connected'
      : 'devices.notConnected';
  return (
    <article
      className="device-card"
      data-source-kind="sensor"
      aria-label={device?.name ?? t('devices.kind.sensor')}
    >
      <header>
        <h3>{device?.name ?? t('devices.kind.sensor')}</h3>
        <span className="device-state" data-connected={sensor?.selected ? status.connected : undefined}>
          {t(state)}
        </span>
      </header>
      {(status.battery_pct != null || status.signal_pct != null) && (
        <p className="device-meters">
          {status.battery_pct != null && t('devices.battery', { pct: Math.round(status.battery_pct) })}{' '}
          {status.signal_pct != null && t('devices.signal', { pct: Math.round(status.signal_pct) })}
        </p>
      )}
      {errors.map((message) => (
        <p key={message} className="settings-warning" role="alert">
          {message}
        </p>
      ))}
      <ul className="device-list" aria-label={t('devices.streams')}>
        {source.streams.map(({ kind, rate_hz }) => {
          const counts = sensor?.streams.find((stream) => stream.kind === kind.id);
          const rate = counts?.measured_rate_hz ?? rate_hz;
          const lost = (counts?.lost ?? 0) + (counts?.dropped_samples ?? 0);
          const refused = counts?.refused ?? 0;
          return (
            <li key={kind.id} data-stream-kind={kind.id}>
              {kindName(kind.id)}
              {rate != null &&
                ` · ${t('sensor.rate', { rate: rate >= 10 ? Math.round(rate) : rate.toFixed(1) })}`}
              {lost > 0 && ` · ${tCount('sensor.lost', lost, { count: lost })}`}
              {refused > 0 && ` · ${tCount('sensor.refused', refused, { count: refused })}`}
            </li>
          );
        })}
      </ul>
      {sensor?.selected && (
        <p className="device-controls">
          {sensor.clock
            ? t(`sensor.clock.${sensor.clock.quality}`, {
                ms: ((sensor.clock.residual_us ?? 0) / 1000).toFixed(1),
              })
            : t('sensor.clock.none')}
          {sensor.losses > 0 && ` ${tCount('sensor.losses', sensor.losses, { count: sensor.losses })}`}
        </p>
      )}
      {device && (
        <p className="device-controls">
          {transportLabel(device.transport)}
          {sensor?.firmware && ` · ${t('sensor.firmware', { version: sensor.firmware })}`}
        </p>
      )}
      {canSelect && device && sensor && (
        <button
          type="button"
          className="button button-secondary sensor-select"
          disabled={busy || (!sensor.selected && !device.available)}
          onClick={() => void change(device.id, !sensor.selected)}
        >
          {t(sensor.selected ? 'sensor.forget' : 'sensor.select')}
        </button>
      )}
    </article>
  );
}
