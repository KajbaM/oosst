import { sensorKind } from './sensorKinds';

/** Header of a sensor frame (docs/17 §3.5.4). */
const HEADER_BYTES = 20;
const TIME_BYTES = 8;
/** The channels of the sensors in the welcome of the station. */
const CHANNEL_PREFIX = 'sensor.';

/** The newest values of one stream of a sensor. */
export interface SensorReading {
  kind: string;
  /** `sensor.number` of the device in `GET /api/v1/devices/sources`. */
  source: number;
  /** One value for each channel of the kind, in its unit. */
  values: number[];
  /** Client time of the arrival, ms. */
  receivedMs: number;
}

/**
 * The code, the device and the newest values of a sensor frame; `null` for
 * a frame that is not valid. A frame with a reduced view has the smallest
 * and the largest value of each interval: the value is then the one with
 * the larger magnitude, so a peak shows.
 */
export function decodeSensorFrame(
  buffer: ArrayBuffer,
): { code: number; source: number; values: number[] } | null {
  if (buffer.byteLength <= HEADER_BYTES) return null;
  const view = new DataView(buffer);
  const count = view.getUint16(2, true);
  const mode = view.getUint8(12);
  if (view.getUint8(1) !== 1 || count === 0 || mode > 1) return null;
  const size = (buffer.byteLength - HEADER_BYTES) / count;
  const numbers = (size - TIME_BYTES) / 4;
  if (!Number.isInteger(numbers) || numbers < 1 || (mode === 1 && numbers % 2 !== 0)) return null;
  const at = buffer.byteLength - numbers * 4;
  const read = (index: number) => view.getFloat32(at + index * 4, true);
  const channels = mode === 1 ? numbers / 2 : numbers;
  const values = Array.from({ length: channels }, (_, index) => {
    const value = read(index);
    if (mode === 0) return value;
    const largest = read(index + channels);
    return Math.abs(largest) >= Math.abs(value) ? largest : value;
  });
  return { code: view.getUint8(0), source: view.getUint8(13), values };
}

/** Whether a binary message is a sensor frame: the codes from 0x10 (docs/17 §3.9). */
export function isSensorFrame(buffer: ArrayBuffer): boolean {
  return buffer.byteLength > 0 && new DataView(buffer).getUint8(0) >= 0x10;
}

export function isSensorChannel(channel: unknown): channel is string {
  return typeof channel === 'string' && channel.startsWith(CHANNEL_PREFIX);
}

/**
 * The newest value of each sensor stream (FR-SEN-009). The station sends the
 * sensor channels only while a view of this page shows them. The values do
 * not go through the state of the app: a view reads them some times each
 * second.
 */
export class LiveSensors {
  private kinds = new Map<number, string>();
  private readonly readings = new Map<string, SensorReading>();
  private views = 0;
  /** The connection sets this, and gets a call when `wanted` changes. */
  onWanted: (() => void) | null = null;

  /** Whether a view shows the values. */
  get wanted(): boolean {
    return this.views > 0;
  }

  /** A view starts to show the values. The result ends it. */
  show(): () => void {
    this.views += 1;
    if (this.views === 1) this.onWanted?.();
    return () => {
      this.views -= 1;
      if (this.views > 0) return;
      this.readings.clear();
      this.onWanted?.();
    };
  }

  /** Reads `welcome.data.binary_codes`: the sensor channels of this client. */
  welcome(codes: unknown): void {
    this.kinds = new Map();
    this.readings.clear();
    const channels = Object.entries(typeof codes === 'object' && codes !== null ? codes : {}).filter(
      (entry): entry is [string, number] => isSensorChannel(entry[0]) && typeof entry[1] === 'number',
    );
    for (const [channel, code] of channels) this.kinds.set(code, channel.slice(CHANNEL_PREFIX.length));
  }

  receive(buffer: ArrayBuffer, nowMs: number): void {
    const frame = decodeSensorFrame(buffer);
    const kind = frame && this.kinds.get(frame.code);
    if (!frame || !kind || !this.wanted) return;
    const { source, values } = frame;
    this.readings.set(`${source} ${kind}`, { kind, source, values, receivedMs: nowMs });
  }

  /** Whether this client gets the kind: the station gives some kinds only to the owner. */
  offers(kind: string): boolean {
    return sensorKind(kind) !== undefined && [...this.kinds.values()].includes(kind);
  }

  reading(source: number, kind: string): SensorReading | null {
    return this.readings.get(`${source} ${kind}`) ?? null;
  }
}

export const liveSensors = new LiveSensors();
