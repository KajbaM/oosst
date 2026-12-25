import SettingsForm from '../SettingsForm';
import { t } from '../i18n';
import { useLoad } from '../useLoad';
import { useViewSetting } from '../viewSettings';
import { SENSOR_VALUES_VIEW } from './sensorView';
import './sensors.css';

/** `GET /api/v1/devices/sensors` (docs/17 §4.1). */
interface SensorTransports {
  enabled: boolean;
  transports: string[];
}

/**
 * The settings of the external sensors below the device cards (FR-SEN-002,
 * FR-SEN-009). A station that has no way to connect a sensor does not show
 * them, because they would have no function (A11).
 */
export default function SensorSettings() {
  const { data } = useLoad<SensorTransports>('/api/v1/devices/sensors');
  const [shown, setShown] = useViewSetting(...SENSOR_VALUES_VIEW);
  if (!data?.transports.length) return null;
  return (
    <>
      <SettingsForm group="sensors" />
      <label className="sensor-switch">
        <input type="checkbox" checked={shown} onChange={(event) => setShown(event.target.checked)} />{' '}
        {t('sensor.showValues')}
      </label>
    </>
  );
}
