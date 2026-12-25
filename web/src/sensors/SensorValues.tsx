import { useEffect, useState } from 'react';
import type { SourceListing } from '../DeviceManager';
import { t } from '../i18n';
import { useLoad } from '../useLoad';
import { liveSensors } from './liveSensors';
import { sensorKind, sensorLabel, sensorUnit } from './sensorKinds';
import './sensors.css';

/** A value older than this is not the value of now (FR-SEN-009). */
const OLD_MS = 5000;
const REFRESH_MS = 250;
/** Time between two reads of the list of the selected sensors. */
const LIST_MS = 5000;

/**
 * Kinds that do not show when the sensor also gives the better value: the
 * heart rate in place of the beat interval, and the breath rate in place of
 * the breath signal.
 */
const REPLACED: Readonly<Record<string, string>> = { 'hr.rr.v1': 'hr.bpm.v1', 'resp.v1': 'resp.rate.v1' };

interface Tile {
  key: string;
  label: string;
  device: string;
  unit: string;
  /** More than one channel, for example the three axes of an IMU. */
  wide: boolean;
  /** The text of the value, or `null` for no data. */
  text: string | null;
}

/** Three digits are sufficient for a value that changes all the time. */
function format(value: number): string {
  const size = Math.abs(value);
  return value.toFixed(size >= 100 ? 0 : size >= 10 ? 1 : 2);
}

/** The tiles of the selected sensors at client time `nowMs`. */
export function sensorTiles(sources: readonly SourceListing[], nowMs: number): Tile[] {
  return sources.flatMap((source) => {
    const { sensor } = source;
    if (!sensor?.selected || sensor.number === null) return [];
    const number = Math.min(sensor.number, 255);
    const device = source.devices[0]?.name ?? '';
    const kinds = source.streams.map((stream) => stream.kind.id);
    return kinds
      .filter((id) => liveSensors.offers(id) && !kinds.includes(REPLACED[id] ?? ''))
      .flatMap((id) => {
        const channels = sensorKind(id)?.channels ?? [];
        const reading = liveSensors.reading(number, id);
        const fresh = reading !== null && nowMs - reading.receivedMs <= OLD_MS ? reading : null;
        const plotted = channels
          .map((channel, index) => ({ ...channel, index }))
          .filter((channel) => channel.tags.includes('plot'));
        return [...new Set(plotted.map((channel) => channel.unit))].map((unit) => {
          const channelsOfUnit = plotted.filter((channel) => channel.unit === unit);
          const values = channelsOfUnit
            .map((channel) => fresh?.values[channel.index])
            .filter((value): value is number => value !== undefined && Number.isFinite(value));
          const whole = id === 'hr.bpm.v1';
          return {
            key: `${number} ${id} ${unit}`,
            label: sensorLabel(id, unit),
            device,
            unit: sensorUnit(id, unit),
            wide: channelsOfUnit.length > 1,
            text: values.length
              ? values.map((value) => (whole ? value.toFixed(0) : format(value))).join(' / ')
              : null,
          };
        });
      });
  });
}

/**
 * The newest value of each selected sensor (FR-SEN-009), for the Live view
 * and the Coach view. The station sends the values only while this shows.
 */
export default function SensorValues() {
  const { data, error } = useLoad<SourceListing[]>('/api/v1/devices/sources', { pollMs: LIST_MS });
  const [now, setNow] = useState(() => performance.now());
  useEffect(() => liveSensors.show(), []);
  useEffect(() => {
    const timer = window.setInterval(() => setNow(performance.now()), REFRESH_MS);
    return () => window.clearInterval(timer);
  }, []);
  const tiles = sensorTiles(data ?? [], now);
  return (
    <section className="sensor-values" aria-label={t('sensor.values')}>
      {tiles.length > 0 && (
        <dl className="live-tiles">
          {tiles.map((tile) => (
            <div
              key={tile.key}
              className={tile.wide ? 'live-tile wide' : 'live-tile'}
              title={tile.device}
              data-sensor-value={tile.key}
              data-no-data={tile.text === null}
            >
              <dt>{tile.label}</dt>
              <dd>
                {tile.text ?? t('sensor.noData')}
                {tile.text !== null && <small>{tile.unit}</small>}
              </dd>
            </div>
          ))}
        </dl>
      )}
      {data && tiles.length === 0 && <p className="coach-empty">{t('sensor.noneSelected')}</p>}
      {error && (
        <p className="settings-warning" role="alert">
          {t('devices.loadError', { message: error })}
        </p>
      )}
    </section>
  );
}
