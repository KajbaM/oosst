import { useLoad } from '../useLoad';

/** `GET /api/v1/devices/sensors` (docs/17 §4.1). */
interface SensorTransports {
  enabled: boolean;
  transports: string[];
}

/**
 * True when this station has a way to connect an external sensor. Without
 * one, the sensor controls would have no function (A11), so they do not show.
 */
export function useCanConnectSensors(): boolean {
  const { data } = useLoad<SensorTransports>('/api/v1/devices/sensors');
  return Boolean(data?.transports.length);
}
