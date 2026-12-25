import { stream_kinds_json } from '../../pkg/oosst_wasm';
import { t, type MessageKey } from '../i18n';

/** One channel of the stream registry (docs/18 §1 X1). */
interface KindChannel {
  name: string;
  unit: string;
  tags: string[];
}

/** One kind of the stream registry of the core. */
export interface StreamKind {
  id: string;
  tags: string[];
  channels: KindChannel[];
}

let registry: StreamKind[] | null = null;

/** The kinds of the external sensors, for example `trigger.force.v1` (FR-EXT-001). */
export function sensorKinds(): StreamKind[] {
  registry ??= (JSON.parse(stream_kinds_json()) as StreamKind[]).filter((kind) =>
    kind.tags.includes('sensor'),
  );
  return registry;
}

export function sensorKind(id: string): StreamKind | undefined {
  return sensorKinds().find((kind) => kind.id === id);
}

/** The names of the quantities. The key is the kind, and the unit when a kind has more than one. */
const LABELS: Readonly<Record<string, MessageKey>> = {
  'hr.bpm.v1': 'sensor.heartRate',
  'hr.rr.v1': 'sensor.beatInterval',
  'imu.v1 g': 'sensor.acceleration',
  'imu.v1 deg/s': 'sensor.angularRate',
  'resp.v1': 'sensor.breath',
  'resp.rate.v1': 'sensor.breathRate',
  'trigger.force.v1': 'sensor.triggerForce',
  'ecg.v1': 'sensor.ecg',
};

/** The name of a quantity. A kind that this version does not name shows its id. */
export function sensorLabel(kind: string, unit: string): string {
  const key = LABELS[kind] ?? LABELS[`${kind} ${unit}`];
  return key ? t(key) : kind;
}

/** The unit as the user reads it. */
export function sensorUnit(kind: string, unit: string): string {
  if (kind === 'hr.bpm.v1') return t('sensor.unit.bpm');
  if (unit === '1/min') return t('sensor.unit.perMinute');
  if (unit === 'deg/s') return t('sensor.unit.degreesPerSecond');
  return unit;
}
