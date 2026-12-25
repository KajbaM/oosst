import SettingsForm from '../SettingsForm';
import { useLoad } from '../useLoad';

/** `GET /api/v1/devices/sensors` (docs/17 §4.1). */
interface SensorTransports {
  enabled: boolean;
  transports: string[];
}

/**
 * The settings of the external sensors below the device cards (FR-SEN-002).
 * A station that has no way to connect a sensor does not show
 * them, because they would have no function (A11).
 */
export default function SensorSettings() {
  const { data } = useLoad<SensorTransports>('/api/v1/devices/sensors');
  if (!data?.transports.length) return null;
  return <SettingsForm group="sensors" />;
}
