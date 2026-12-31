import { Camera } from 'lucide-react';
import { t } from './i18n';
import { cameraBackendLabel, noCamerasText } from './platform';
import type { CameraDevice } from './types';

/** USB id, serial, port and link speed of a camera (FR-CAP-001). */
function identityText(device: CameraDevice): string[] {
  const identity = device.identity;
  const items: string[] = [];
  if (identity?.vendor_id && identity.product_id)
    items.push(t('camera.usb', { vendor_id: identity.vendor_id, product_id: identity.product_id }));
  if (identity?.serial) items.push(t('camera.serial', { serial: identity.serial }));
  if (identity?.usb_port) items.push(t('camera.port', { usb_port: identity.usb_port }));
  if (device.usb_speed_mbps) items.push(t('camera.usbSpeed', { usb_speed_mbps: device.usb_speed_mbps }));
  return items;
}

interface Props {
  devices: CameraDevice[];
  /** The selected camera, also while it is not connected. */
  deviceId: string;
  loading: boolean;
  backend: string | undefined;
  onSelect: (deviceId: string) => void;
}

/** The selection of the camera and its identity (FR-CAP-001). */
export default function CameraDeviceBand({ devices, deviceId, loading, backend, onSelect }: Props) {
  const device = devices.find((item) => item.id === deviceId) ?? null;
  const disconnected = deviceId !== '' && !loading && !device;
  return (
    <section className="settings-band">
      <div className="settings-section-heading">
        <span className="settings-section-icon">
          <Camera size={17} />
        </span>
        <div>
          <span className="eyebrow" data-testid="camera-backend">
            {cameraBackendLabel(backend).toUpperCase()}
          </span>
          <h2>{t('camera.cameraDevice')}</h2>
        </div>
      </div>
      <div className="device-picker-row">
        <label className="settings-label" htmlFor="camera-device">
          {t('camera.device')}
        </label>
        <select
          id="camera-device"
          value={deviceId}
          onChange={(event) => onSelect(event.target.value)}
          disabled={loading || devices.length === 0}
        >
          {disconnected && (
            <option value={deviceId}>{t('camera.notConnectedOption', { id: deviceId })}</option>
          )}
          {devices.length === 0 && !disconnected && (
            <option value="">{loading ? t('camera.loadingCameras') : noCamerasText(backend)}</option>
          )}
          {devices.map((item) => (
            <option key={item.id} value={item.id} disabled={!item.available}>
              {item.name}
              {devices.some((other) => other !== item && other.name === item.name) && ` · ${item.id}`}
              {item.available ? '' : t('camera.unavailable')}
            </option>
          ))}
        </select>
        {disconnected && <span className="device-state">{t('camera.notConnected')}</span>}
        {device && (
          <span className={`device-state ${device.available ? 'device-state-ready' : ''}`}>
            {device.available ? t('camera.ready') : t('camera.accessRequired')}
          </span>
        )}
      </div>
      {device && (
        <div className="device-detail-row" aria-label={t('camera.cameraIdentity')}>
          <span>{device.path}</span>
          <span>{device.driver ?? cameraBackendLabel(backend)}</span>
          <span>{device.bus ?? t('camera.busDetailsUnavailable')}</span>
          {identityText(device).map((item) => (
            <span key={item}>{item}</span>
          ))}
        </div>
      )}
    </section>
  );
}
