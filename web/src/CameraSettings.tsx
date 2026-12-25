import { useEffect, useRef, useState, type KeyboardEvent } from 'react';
import { AlertTriangle, Camera, Crosshair, Maximize, Minimize, RefreshCw } from 'lucide-react';
import AudioSettings from './AudioSettings';
import CameraControls from './CameraControls';
import DetectionSettings from './DetectionSettings';
import { FrameWidthContext } from './frameWidth';
import { useFullscreen } from './fullscreen';
import { useLatest } from './useLatest';
import { PreviewWindowLink } from './PreviewPage';
import ThresholdEditor from './ThresholdEditor';
import TraceSettings from './TraceSettings';
import TrackingSettings from './TrackingSettings';
import ShooterProfiles from './ShooterProfiles';
import EquipmentProfiles from './EquipmentProfiles';
import PresetLibrary from './PresetLibrary';
import StationSettings from './StationSettings';
import SettingsTransfer from './SettingsTransfer';
import DataSettings from './DataSettings';
import ScoringMetricsSettings from './ScoringMetricsSettings';
import TargetLibrary from './TargetLibrary';
import CameraPreview from './CameraPreview';
import { PREVIEW_LIMIT_KEYS, PreviewLimitFields } from './previewLimits';
import { type DebugView } from './PreviewDebugOverlay';
import CalibrationSettings from './CalibrationSettings';
import CalibrationWizard from './CalibrationWizard';
import DeviceManager from './DeviceManager';
import NetworkSettings from './NetworkSettings';
import SettingsNav, { useSettingsGroup } from './SettingsNav';
import { settingsOfHiddenGroups } from './settingsGroups';
import { type PreviewOrientation } from './previewOrientation';
import { useEquipment } from './equipment';
import { changeSettings, requestJson } from './api';
import type {
  CameraCalibration,
  CameraDevice,
  CameraDetection,
  CameraFrameRate,
  CameraModes,
  CameraModeSetting,
  CameraPerformance,
  CameraSettingsSnapshot,
} from './types';
import LiveFocusMeter from './FocusMeter';
import CameraPerformanceRow from './CameraPerformanceRow';
import { t } from './i18n';
import {
  AdvancedChangedNotice,
  showsSetting,
  UiModeSwitch,
  useHiddenSettings,
  useShowsAny,
  useUiMode,
} from './uiMode';
import { cameraBackendLabel, noCamerasText, parsePlatform, type StationPlatform } from './platform';

/** Enter applies a zero field, as the loss of the focus does. */
function blurOnEnter(event: KeyboardEvent<HTMLInputElement>) {
  if (event.key === 'Enter') event.currentTarget.blur();
}

function preferredMode(modes: CameraModes): CameraModeSetting | null {
  const rank = (fourcc: string) => {
    if (fourcc === 'GREY' || fourcc === 'Y800') return 0;
    if (fourcc === 'MJPG') return 1;
    if (fourcc === 'YUYV') return 2;
    return 3;
  };
  const formats = [...modes.formats].sort((left, right) => rank(left.fourcc) - rank(right.fourcc));
  for (const format of formats) {
    const sizes = [...format.sizes].sort((left, right) => {
      const leftDefault = left.width === 640 && left.height === 480;
      const rightDefault = right.width === 640 && right.height === 480;
      if (leftDefault !== rightDefault) return leftDefault ? -1 : 1;
      return right.width * right.height - left.width * left.height;
    });
    for (const size of sizes) {
      const rate = [...size.frame_rates].sort((left, right) => right.fps - left.fps)[0];
      if (rate)
        return {
          fourcc: format.fourcc,
          width: size.width,
          height: size.height,
          interval_numerator: rate.interval_numerator,
          interval_denominator: rate.interval_denominator,
        };
    }
  }
  return null;
}

type ThresholdMode = 'otsu' | 'adaptive' | 'fixed';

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

function modeText(mode: CameraModeSetting): string {
  const fps = mode.interval_denominator / Math.max(mode.interval_numerator, 1);
  return t('camera.modeLabel', {
    fourcc: mode.fourcc.trim(),
    width: mode.width,
    height: mode.height,
    fps: fps.toFixed(fps % 1 === 0 ? 0 : 2),
  });
}

/** Bandwidth estimate of the chosen mode and a lower mode when it does not fit (FR-CAP-002). */
function BandwidthNote({
  rate,
  usb,
  onUse,
}: {
  rate: CameraFrameRate | null;
  usb: CameraModes['usb'];
  onUse: (mode: CameraModeSetting) => void;
}) {
  const bandwidth = rate?.bandwidth;
  if (!bandwidth || bandwidth.estimate_mb_s === null) return null;
  const link = usb?.speed_mbps
    ? t('camera.mbitSUsbLink', { speed_mbps: usb.speed_mbps })
    : t('camera.usbLinkSpeedUnknown');
  const budget =
    bandwidth.budget_mb_s !== null
      ? t('camera.budgetSuffix', { budget_mb_s: bandwidth.budget_mb_s.toFixed(1) })
      : '';
  const level =
    bandwidth.level === 'insufficient'
      ? t('camera.notEnoughUsbBandwidth')
      : bandwidth.level === 'tight'
        ? t('camera.usbBandwidthTightOther')
        : '';
  return (
    <div
      className={`bandwidth-note bandwidth-${bandwidth.level}`}
      role="status"
      aria-label={t('camera.usbBandwidth')}
    >
      {t('camera.bandwidthAbout')} {bandwidth.estimate_mb_s.toFixed(1)} {t('camera.mbPerS')}
      {budget} ({link}){level}
      {bandwidth.suggested && (
        <button
          type="button"
          className="button button-secondary"
          onClick={() => bandwidth.suggested && onUse(bandwidth.suggested)}
        >
          {t('camera.use', { modeText: modeText(bandwidth.suggested) })}
        </button>
      )}
    </div>
  );
}

/** The Settings parts that the role can use (FR-NET-003); the station checks each request. */
interface Props {
  sections?: { cameraDevice: boolean; network: boolean; wizard: boolean; teach: boolean };
  /** Opens the Live view, the next step after the calibration wizard. */
  onLive?: () => void;
}

/** A mode selection that waits for the end of the change before it. */
interface ModeChange {
  deviceId: string;
  mode: CameraModeSetting;
}

export default function CameraSettings({
  sections = { cameraDevice: true, network: true, wizard: true, teach: true },
  onLive,
}: Props) {
  const [devices, setDevices] = useState<CameraDevice[]>([]);
  // The camera back end names the adapter: V4L2, Media Foundation or the simulator (NFR-PORT-001).
  const [platform, setPlatform] = useState<StationPlatform | null>(null);
  const [targets, setTargets] = useState<{ id: string; name: string }[]>([]);
  const [deviceId, setDeviceId] = useState('');
  // A camera can answer after seconds. The answer of a camera that is not
  // selected any more does not change the page.
  const shownDevice = useLatest(deviceId);
  const [targetId, setTargetId] = useState('issf_10m_air_pistol');
  const [savedSettings, setSavedSettings] = useState<CameraSettingsSnapshot | null>(null);
  const [modes, setModes] = useState<CameraModes | null>(null);
  const [modesFailed, setModesFailed] = useState(false);
  const [modeChoice, setModeChoice] = useState<CameraModeSetting | null>(null);
  const nextMode = useRef<ModeChange | null>(null);
  const changingMode = useRef(false);
  const [activeMode, setActiveMode] = useState<CameraModeSetting | null>(null);
  const [loading, setLoading] = useState(true);
  const [previewing, setPreviewing] = useState(false);
  const previewBand = useRef<HTMLElement>(null);
  const fullscreen = useFullscreen(previewBand);
  const [debugView, setDebugView] = useState<DebugView>('raw');
  const [pipelinePerformance, setPipelinePerformance] = useState<CameraPerformance | null>(null);
  // D1 threshold settings live in the station settings document (A3).
  const [threshold, setThreshold] = useState<number | null>(null);
  const [thresholdMode, setThresholdMode] = useState<ThresholdMode | null>(null);
  const thresholdTimer = useRef<number | undefined>(undefined);
  const [detection, setDetection] = useState<CameraDetection | null>(null);
  const [detecting, setDetecting] = useState(false);
  const [calibration, setCalibration] = useState<CameraCalibration | null>(null);
  const [zeroX, setZeroX] = useState('0');
  const [zeroY, setZeroY] = useState('0');
  // The orientation that Settings → Calibration loaded, with its target. For
  // another target, or before the Calibration group opens, the preview reads
  // the current calibration itself.
  const [orientation, setOrientation] = useState<{ targetId: string; value: PreviewOrientation } | null>(
    null,
  );
  const [error, setError] = useState('');
  // A different current equipment profile holds other equip settings
  // (FR-PRO-002): the sections read them again when `generation` changes.
  const { generation } = useEquipment();
  // FR-SET-013: the view shows one group at a time.
  const [group, selectGroup] = useSettingsGroup();
  // The versions that the calibration wizard stored while this page is open.
  const [wizardVersions, setWizardVersions] = useState(0);
  const [wizardRuns, setWizardRuns] = useState(false);
  // FR-UI-008: the simple mode hides the threshold and the debug view. The
  // caller puts the view in a `HiddenSettingsGroup`, which counts the
  // hidden settings of the selected group that are not the default.
  const [uiMode] = useUiMode();
  const selectedDevice = devices.find((device) => device.id === deviceId) ?? null;
  /** The saved camera is not in the list of the connected cameras. */
  const disconnected = deviceId !== '' && !loading && !selectedDevice;
  const selectedFormat = modes?.formats.find((format) => format.fourcc === modeChoice?.fourcc) ?? null;
  const selectedSize =
    selectedFormat?.sizes.find(
      (size) => size.width === modeChoice?.width && size.height === modeChoice?.height,
    ) ?? null;
  const selectedRate =
    selectedSize?.frame_rates.find(
      (rate) =>
        rate.interval_numerator === modeChoice?.interval_numerator &&
        rate.interval_denominator === modeChoice?.interval_denominator,
    ) ?? null;

  async function loadDevices() {
    setLoading(true);
    setError('');
    try {
      // The targets and the stored values show at once. The cameras can need
      // some seconds.
      const [availableDevices, savedSettings] = await Promise.all([
        requestJson<CameraDevice[]>('/api/v1/devices/cameras'),
        requestJson<CameraSettingsSnapshot>('/api/v1/settings').then((stored) => {
          setSavedSettings(stored);
          if (stored.selected_device_id) setDeviceId(stored.selected_device_id);
          return stored;
        }),
        requestJson<{ id: string; name: string }[]>('/api/v1/targets').then(setTargets),
      ]);
      setDevices(availableDevices);
      // The saved camera stays selected while it is not connected. Without a
      // saved camera, the page selects the first camera that is ready.
      const preferredId = savedSettings.selected_device_id;
      const firstReady = availableDevices.find((device) => device.available)?.id;
      setDeviceId(preferredId ?? firstReady ?? availableDevices[0]?.id ?? '');
      if (!preferredId && firstReady) {
        await requestJson<CameraSettingsSnapshot>('/api/v1/settings/camera', {
          method: 'PUT',
          body: JSON.stringify({ device_id: firstReady }),
        });
      }
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : t('camera.couldNotEnumerateCameras'));
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    void requestJson<{ settings: { d1: { threshold: number; threshold_mode: ThresholdMode } } }>(
      '/api/v1/settings/app',
    )
      .then(({ settings }) => {
        setThreshold(settings.d1.threshold);
        setThresholdMode(settings.d1.threshold_mode);
      })
      .catch((reason: unknown) =>
        setError(reason instanceof Error ? reason.message : t('camera.detectionSettingsUnavailable')),
      );
  }, [generation]);

  /** Reads the calibrations again after the Calibration section stored a version. */
  function reloadCalibration() {
    void requestJson<CameraSettingsSnapshot>('/api/v1/settings')
      .then(setSavedSettings)
      .catch((reason: unknown) =>
        setError(reason instanceof Error ? reason.message : t('camera.couldNotReadCamera')),
      );
  }

  function saveD1(patch: { threshold?: number; threshold_mode?: ThresholdMode }) {
    void changeSettings('/api/v1/settings/app', {
      method: 'PATCH',
      body: JSON.stringify({ d1: patch }),
    }).catch((reason: unknown) =>
      setError(reason instanceof Error ? reason.message : t('camera.detectionSettingsCouldNot')),
    );
  }

  useEffect(() => {
    void loadDevices();
  }, [generation]);

  useEffect(() => {
    // An older station has no platform; the section then names no back end.
    void requestJson<unknown>('/api/v1/info')
      .then((info) => setPlatform(parsePlatform(info)))
      .catch(() => setPlatform(null));
  }, []);

  useEffect(() => {
    if (!selectedDevice) {
      setModes(null);
      return;
    }
    if (!selectedDevice.available) {
      setModes(null);
      setError(selectedDevice.diagnostic ?? t('camera.cameraUnavailable'));
      return;
    }
    let active = true;
    setError('');
    // The modes and the check result of another camera go at once.
    setModes(null);
    setModesFailed(false);
    setModeChoice(null);
    setActiveMode(null);
    setDetection(null);
    const encodedId = encodeURIComponent(selectedDevice.id);
    void Promise.all([
      requestJson<CameraModes>(`/api/v1/devices/cameras/${encodedId}/modes`),
      // The page shows the stored values now, not after the modes: a scale
      // lock during a slow read of the modes would go from the page.
      requestJson<CameraSettingsSnapshot>('/api/v1/settings').then((stored) => {
        if (active) setSavedSettings(stored);
        return stored;
      }),
    ])
      .then(([cameraModes, savedSettings]) => {
        if (!active) return;
        setModes(cameraModes);
        const usedMode = cameraModes.fallback_mode ?? savedSettings.modes[selectedDevice.id] ?? null;
        setModeChoice(usedMode ?? preferredMode(cameraModes));
        setActiveMode(usedMode);
      })
      .catch((reason: unknown) => {
        if (!active) return;
        setModesFailed(true);
        setError(reason instanceof Error ? reason.message : t('camera.couldNotReadCamera'));
      });
    return () => {
      active = false;
    };
  }, [selectedDevice]);

  useEffect(() => {
    // A saved camera that is not connected keeps its scale lock.
    const selectedCalibration = savedSettings?.calibrations[`${deviceId}|${targetId}`] ?? null;
    setCalibration(selectedCalibration);
    setZeroX(String(selectedCalibration?.zero_x_mm ?? 0));
    setZeroY(String(selectedCalibration?.zero_y_mm ?? 0));
  }, [savedSettings, deviceId, targetId]);

  useEffect(() => {
    setPipelinePerformance(null);
    if (!previewing || !deviceId) return;
    let active = true;
    let timer: number | undefined;
    let previous: CameraPerformance | null = null;
    async function poll() {
      try {
        const current = await requestJson<CameraPerformance | null>(
          `/api/v1/devices/cameras/${encodeURIComponent(deviceId)}/performance`,
        );
        if (!active) return;
        if (current?.running) {
          const interval = previous ? current.elapsed_s - previous.elapsed_s : 0;
          setPipelinePerformance(
            previous && interval > 0
              ? {
                  ...current,
                  capture_fps: (current.captured - previous.captured) / interval,
                  processing_fps: (current.processed - previous.processed) / interval,
                  preview_fps: (current.preview_sent - previous.preview_sent) / interval,
                }
              : current,
          );
          previous = current;
        } else {
          setPipelinePerformance(null);
          previous = null;
        }
      } catch (reason) {
        if (active)
          setError(reason instanceof Error ? reason.message : t('camera.cameraPerformanceUnavailable'));
      } finally {
        if (active) timer = window.setTimeout(() => void poll(), 1000);
      }
    }
    void poll();
    return () => {
      active = false;
      window.clearTimeout(timer);
    };
  }, [previewing, deviceId]);

  /** Selects a camera. The page keeps the former one when the station refuses the choice. */
  async function selectDevice(nextDeviceId: string) {
    setPreviewing(false);
    if (!nextDeviceId) return;
    try {
      await requestJson<CameraSettingsSnapshot>('/api/v1/settings/camera', {
        method: 'PUT',
        body: JSON.stringify({ device_id: nextDeviceId }),
      });
      setDeviceId(nextDeviceId);
      setError('');
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : t('camera.couldNotSaveSelected'));
    }
  }

  /**
   * Applies a capture mode at once (owner decision 2026-12-16); the camera
   * opens again. One change runs at a time. Of the modes that the user
   * selects during a change, only the last one follows, so the camera ends
   * in the mode that the page shows.
   */
  async function applyMode(mode: CameraModeSetting) {
    setModeChoice(mode);
    if (!selectedDevice) return;
    nextMode.current = { deviceId: selectedDevice.id, mode };
    if (changingMode.current) return;
    changingMode.current = true;
    while (nextMode.current) {
      const { deviceId, mode: wanted }: ModeChange = nextMode.current;
      nextMode.current = null;
      await sendMode(deviceId, wanted);
    }
    changingMode.current = false;
  }

  async function sendMode(deviceId: string, mode: CameraModeSetting) {
    const shown = () => shownDevice.current === deviceId;
    try {
      const actual = await requestJson<CameraModeSetting>(
        `/api/v1/devices/cameras/${encodeURIComponent(deviceId)}/mode`,
        { method: 'PUT', body: JSON.stringify(mode) },
      );
      if (!shown()) return;
      if (!nextMode.current) setModeChoice(actual);
      setActiveMode(actual);
      setError('');
      // A running preview continues: the station keeps its stream.
    } catch (reason) {
      if (shown() && !nextMode.current) setModeChoice(activeMode ?? (modes ? preferredMode(modes) : null));
      setError(reason instanceof Error ? reason.message : t('camera.cameraModeCouldNot'));
    }
  }

  async function checkTarget() {
    if (!selectedDevice) return;
    setDetecting(true);
    setError('');
    try {
      const result = await requestJson<CameraDetection>(
        `/api/v1/devices/cameras/${encodeURIComponent(selectedDevice.id)}/detection`,
      );
      if (shownDevice.current !== selectedDevice.id) return;
      setDetection(result);
      setPreviewing(true);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : t('camera.cameraTargetDetectionFailed'));
    } finally {
      setDetecting(false);
    }
  }

  async function lockScale() {
    if (!selectedDevice) return;
    setDetecting(true);
    setError('');
    try {
      const result = await requestJson<CameraCalibration>(
        `/api/v1/devices/cameras/${encodeURIComponent(selectedDevice.id)}/calibration/scale`,
        { method: 'POST', body: JSON.stringify({ target_id: targetId }) },
      );
      // The page shows the calibration of its camera and target from here.
      setSavedSettings((current) =>
        current
          ? {
              ...current,
              calibrations: { ...current.calibrations, [`${selectedDevice.id}|${targetId}`]: result },
            }
          : current,
      );
      if (shownDevice.current === selectedDevice.id) setPreviewing(true);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : t('camera.scaleLockFailed'));
    } finally {
      setDetecting(false);
    }
  }

  /** Applies the zero when a zero field loses the focus; an unchanged zero is not sent. */
  async function saveZero() {
    if (!selectedDevice || !calibration) return;
    const zeroXmm = Number(zeroX);
    const zeroYmm = Number(zeroY);
    if (
      zeroX.trim() === '' ||
      zeroY.trim() === '' ||
      !Number.isFinite(zeroXmm) ||
      !Number.isFinite(zeroYmm)
    ) {
      setError(t('camera.zeroOffsetsMustValid'));
      return;
    }
    if (zeroXmm === (calibration.zero_x_mm ?? 0) && zeroYmm === (calibration.zero_y_mm ?? 0)) return;
    try {
      const updated = await requestJson<CameraCalibration>(
        `/api/v1/devices/cameras/${encodeURIComponent(selectedDevice.id)}/calibration/zero`,
        {
          method: 'PUT',
          body: JSON.stringify({ target_id: targetId, zero_x_mm: zeroXmm, zero_y_mm: zeroYmm }),
        },
      );
      setSavedSettings((current) =>
        current
          ? {
              ...current,
              calibrations: { ...current.calibrations, [`${selectedDevice.id}|${targetId}`]: updated },
            }
          : current,
      );
      setError('');
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : t('camera.couldNotSaveZero'));
    }
  }

  function chooseFormat(fourcc: string) {
    const format = modes?.formats.find((candidate) => candidate.fourcc === fourcc);
    const size =
      format?.sizes.find((candidate) => candidate.width === 640 && candidate.height === 480) ??
      format?.sizes[0];
    const rate = size?.frame_rates[0];
    if (!format || !size || !rate) return;
    void applyMode({
      fourcc,
      width: size.width,
      height: size.height,
      interval_numerator: rate.interval_numerator,
      interval_denominator: rate.interval_denominator,
    });
  }

  function chooseSize(sizeKey: string) {
    const [width, height] = sizeKey.split('x').map(Number);
    const size = selectedFormat?.sizes.find(
      (candidate) => candidate.width === width && candidate.height === height,
    );
    const rate = size?.frame_rates[0];
    if (!size || !rate || !modeChoice) return;
    void applyMode({
      ...modeChoice,
      width: size.width,
      height: size.height,
      interval_numerator: rate.interval_numerator,
      interval_denominator: rate.interval_denominator,
    });
  }

  function chooseFrameRate(rateKey: string) {
    const rate = selectedSize?.frame_rates.find(
      (candidate) => `${candidate.interval_numerator}/${candidate.interval_denominator}` === rateKey,
    );
    if (rate && modeChoice) {
      void applyMode({
        ...modeChoice,
        interval_numerator: rate.interval_numerator,
        interval_denominator: rate.interval_denominator,
      });
    }
  }

  // The camera, detection and calibration groups share the preview band.
  const vision = group === 'camera' || group === 'detection' || group === 'calibration';
  // FR-SET-001: the Camera page shows only the preview of the band. The target
  // detection, the scale lock and the zero are on the Detection page and on
  // the Calibration page.
  const noTargetTools = group === 'camera';
  const thresholdShown = showsSetting(uiMode, 'd1.threshold_mode');
  // The running wizard has its own preview, and it does the work of the manual tools.
  const wizardShown = group === 'calibration' && wizardRuns;
  const previewShown = previewing && vision && !wizardShown && Boolean(selectedDevice?.available);
  const limitsShown = useShowsAny(PREVIEW_LIMIT_KEYS);
  const toolsShown = !noTargetTools || limitsShown || pipelinePerformance !== null;
  useHiddenSettings(
    ['d1.threshold_mode', 'd1.threshold'],
    vision && !noTargetTools && thresholdMode !== null
      ? { d1: { threshold_mode: thresholdMode, ...(threshold === null ? {} : { threshold }) } }
      : null,
  );

  // A group without a tab in this mode still counts its changed settings (A10).
  const [appSettings, setAppSettings] = useState<unknown>(null);
  useEffect(() => {
    let active = true;
    void requestJson<{ settings: unknown }>('/api/v1/settings/app')
      .then((app) => active && setAppSettings(app.settings))
      .catch(() => undefined);
    return () => {
      active = false;
    };
  }, [group, uiMode, generation]);
  useHiddenSettings(settingsOfHiddenGroups(uiMode), appSettings);

  return (
    <main className={`settings-page settings-layout ${vision ? 'settings-layout-wide' : ''}`}>
      <SettingsNav group={group} onSelect={selectGroup} />
      <div
        className="settings-panel"
        role="tabpanel"
        id="settings-panel"
        aria-labelledby={`settings-tab-${group}`}
        data-settings-group={group}
      >
        <header className="settings-page-heading">
          <div>
            <h1>{t(`settings.nav.${group}`)}</h1>
            <p>{t(`settings.nav.${group}.help`)}</p>
          </div>
          <div className="settings-page-actions">
            {group === 'camera' && (
              <button
                className="button button-secondary"
                onClick={() => void loadDevices()}
                disabled={loading}
              >
                <RefreshCw size={15} className={loading ? 'spinning' : ''} /> {t('camera.rescanDevices')}
              </button>
            )}
            <UiModeSwitch />
          </div>
        </header>
        <AdvancedChangedNotice />

        {/* The preview stays in view beside or above the settings (docs/13 §7.1). */}
        <div className={vision && !wizardShown ? 'settings-columns' : ''}>
          {group === 'camera' && sections.cameraDevice && (
            <section className="settings-band">
              <div className="settings-section-heading">
                <span className="settings-section-icon">
                  <Camera size={17} />
                </span>
                <div>
                  <span className="eyebrow" data-testid="camera-backend">
                    {cameraBackendLabel(platform?.camera_backend).toUpperCase()}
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
                  onChange={(event) => void selectDevice(event.target.value)}
                  disabled={loading || devices.length === 0}
                >
                  {disconnected && (
                    <option value={deviceId}>{t('camera.notConnectedOption', { id: deviceId })}</option>
                  )}
                  {devices.length === 0 && !disconnected && (
                    <option value="">
                      {loading ? t('camera.loadingCameras') : noCamerasText(platform?.camera_backend)}
                    </option>
                  )}
                  {devices.map((device) => (
                    <option key={device.id} value={device.id} disabled={!device.available}>
                      {device.name} · {device.id}
                      {device.available ? '' : t('camera.unavailable')}
                    </option>
                  ))}
                </select>
                {disconnected && <span className="device-state">{t('camera.notConnected')}</span>}
                {selectedDevice && (
                  <span className={`device-state ${selectedDevice.available ? 'device-state-ready' : ''}`}>
                    {selectedDevice.available ? t('camera.ready') : t('camera.accessRequired')}
                  </span>
                )}
              </div>
              {selectedDevice && (
                <div className="device-detail-row" aria-label={t('camera.cameraIdentity')}>
                  <span>{selectedDevice.path}</span>
                  <span>{selectedDevice.driver ?? cameraBackendLabel(platform?.camera_backend)}</span>
                  <span>{selectedDevice.bus ?? t('camera.busDetailsUnavailable')}</span>
                  {identityText(selectedDevice).map((item) => (
                    <span key={item}>{item}</span>
                  ))}
                </div>
              )}
            </section>
          )}

          {/* Hidden, not removed: the band keeps its state in the other groups. */}
          <section
            className={`settings-band preview-band ${previewShown ? 'preview-band-live' : ''}`}
            hidden={!vision || wizardShown}
            aria-label={t('camera.cameraPreview')}
            ref={previewBand}
          >
            <div className="settings-section-heading">
              <span className="settings-section-icon">
                <Camera size={17} />
              </span>
              <div>
                <h2>{t('camera.cameraPreview')}</h2>
              </div>
              {previewShown && selectedDevice && (
                <div className="preview-actions">
                  {fullscreen.toggle && (
                    <button
                      type="button"
                      className="button button-secondary icon-button"
                      aria-label={t(fullscreen.active ? 'preview.exitFullScreen' : 'preview.fullScreen')}
                      title={t(fullscreen.active ? 'preview.exitFullScreen' : 'preview.fullScreen')}
                      onClick={fullscreen.toggle}
                    >
                      {fullscreen.active ? <Minimize size={15} /> : <Maximize size={15} />}
                    </button>
                  )}
                  {!fullscreen.active && (
                    <PreviewWindowLink deviceId={selectedDevice.id} targetId={targetId} />
                  )}
                </div>
              )}
              <button
                className="button button-secondary preview-toggle"
                onClick={() => setPreviewing((current) => !current)}
                disabled={!selectedDevice?.available}
              >
                <Camera size={15} /> {previewing ? t('camera.stopPreview') : t('camera.startPreview')}
              </button>
            </div>
            {previewShown && selectedDevice ? (
              <CameraPreview
                deviceId={selectedDevice.id}
                debugView={uiMode === 'advanced' ? debugView : 'raw'}
                large={fullscreen.active}
                targetId={targetId}
                alt={t('camera.liveFrameSelectedCamera')}
                orientation={orientation?.targetId === targetId ? orientation.value : undefined}
                frameSize={{
                  width: activeMode?.width ?? calibration?.image_width ?? 4,
                  height: activeMode?.height ?? calibration?.image_height ?? 3,
                }}
                onError={(error) =>
                  setError(
                    error ? t('readiness.camera.error', { error }) : t('camera.cameraPreviewFailedCheck'),
                  )
                }
              />
            ) : (
              <div className="camera-preview-empty">{t('camera.previewOffStartingBriefly')}</div>
            )}
            {previewShown && selectedDevice && <LiveFocusMeter deviceId={selectedDevice.id} />}
          </section>

          <div className="settings-columns-rest">
            {/* The wizard is the recommended way, so it comes before the manual values (FR-CAL-007). */}
            {group === 'calibration' && sections.wizard && (
              <CalibrationWizard
                targetId={targetId}
                targets={targets}
                onTarget={setTargetId}
                deviceId={selectedDevice?.available ? selectedDevice.id : ''}
                onVersion={() => {
                  setWizardVersions((count) => count + 1);
                  reloadCalibration();
                }}
                onActive={setWizardRuns}
                onLive={onLive}
              />
            )}
            <section className="settings-band preview-tools" hidden={!vision || !toolsShown || wizardShown}>
              <div className="preview-tools-row" hidden={noTargetTools}>
                <label className="detection-threshold" hidden={noTargetTools || !thresholdShown}>
                  {t('camera.threshold')}
                  <select
                    className="settings-control"
                    data-setting-key="d1.threshold_mode"
                    aria-label={t('camera.thresholdMode')}
                    value={thresholdMode ?? ''}
                    disabled={thresholdMode === null}
                    onChange={(event) => {
                      const mode = event.target.value as ThresholdMode;
                      setThresholdMode(mode);
                      saveD1({ threshold_mode: mode });
                    }}
                  >
                    <option value="otsu">{t('camera.automatic')}</option>
                    <option value="adaptive">{t('camera.adaptiveUnevenLight')}</option>
                    <option value="fixed">{t('camera.fixed')}</option>
                  </select>
                  {thresholdMode === 'fixed' && threshold !== null ? (
                    <ThresholdEditor
                      value={threshold}
                      onChange={(value) => {
                        setThreshold(value);
                        window.clearTimeout(thresholdTimer.current);
                        thresholdTimer.current = window.setTimeout(() => saveD1({ threshold: value }), 250);
                      }}
                    />
                  ) : (
                    <output>{t('camera.auto')}</output>
                  )}
                </label>
                <button
                  className="button button-secondary"
                  hidden={noTargetTools}
                  onClick={() => void checkTarget()}
                  disabled={!selectedDevice?.available || detecting}
                >
                  <Crosshair size={15} /> {detecting ? t('camera.checking') : t('camera.findTarget')}
                </button>
              </div>
              <div
                className={`detection-result ${detection?.found ? 'detection-found' : ''}`}
                role="status"
                hidden={noTargetTools}
              >
                {!detection
                  ? t('camera.targetDetectionHasNot')
                  : detection.found
                    ? t('camera.darkCircleCenterPx', {
                        center_x_px: detection.center_x_px.toFixed(1),
                        center_y_px: detection.center_y_px.toFixed(1),
                        diameter: (detection.radius_px * 2).toFixed(0),
                        confidence: (detection.confidence * 100).toFixed(0),
                        warning:
                          detection.quality === 'low_confidence'
                            ? t('camera.belowTrackingGate')
                            : detection.quality === 'too_small'
                              ? t('camera.belowRecommendedSize')
                              : '',
                      })
                    : t('camera.noRoundDarkTarget')}
              </div>
              <div className="scale-lock-row" hidden={noTargetTools}>
                <label htmlFor="scale-target">{t('camera.issfTarget')}</label>
                <select
                  id="scale-target"
                  className="settings-control"
                  value={targetId}
                  onChange={(event) => setTargetId(event.target.value)}
                >
                  {targets.map((targetOption) => (
                    <option key={targetOption.id} value={targetOption.id}>
                      {targetOption.name}
                    </option>
                  ))}
                </select>
                <button
                  className="button button-secondary"
                  onClick={() => void lockScale()}
                  disabled={!selectedDevice?.available || detecting}
                >
                  <Crosshair size={15} /> {t('camera.lockScale')}
                </button>
                <span className="scale-lock-value">
                  {calibration
                    ? t('camera.pxMm', {
                        px_per_nominal_mm: calibration.px_per_nominal_mm.toFixed(3),
                        image_width: calibration.image_width,
                        image_height: calibration.image_height,
                      })
                    : deviceId && t('camera.scaleNotLocked')}
                </span>
              </div>
              {selectedDevice && calibration && (
                <div className="zero-offset-row" hidden={noTargetTools}>
                  <label>
                    {t('camera.zeroXMm')}
                    <input
                      className="settings-control"
                      type="number"
                      min="-500"
                      max="500"
                      step="0.1"
                      value={zeroX}
                      onChange={(event) => setZeroX(event.target.value)}
                      onBlur={() => void saveZero()}
                      onKeyDown={blurOnEnter}
                    />
                  </label>
                  <label>
                    {t('camera.zeroYMm')}
                    <input
                      className="settings-control"
                      type="number"
                      min="-500"
                      max="500"
                      step="0.1"
                      value={zeroY}
                      onChange={(event) => setZeroY(event.target.value)}
                      onBlur={() => void saveZero()}
                      onKeyDown={blurOnEnter}
                    />
                  </label>
                </div>
              )}
              {calibration?.quality_warning && (
                <div className="calibration-warning" hidden={noTargetTools}>
                  <AlertTriangle size={14} /> {calibration.quality_warning}
                </div>
              )}
              <PreviewLimitFields />
              {pipelinePerformance && <CameraPerformanceRow performance={pipelinePerformance} />}
            </section>

            {group === 'detection' && (
              // The px hints of the settings in % of the image width use the
              // width of the active camera mode (FR-DET-008).
              <FrameWidthContext.Provider
                value={selectedDevice?.available ? (activeMode?.width ?? null) : null}
              >
                <DetectionSettings
                  key={`detection-${generation}`}
                  deviceId={deviceId}
                  debugView={debugView}
                  onDebugViewChange={setDebugView}
                  previewing={previewing && Boolean(selectedDevice?.available)}
                />
                <TrackingSettings key={`tracking-${generation}`} />
              </FrameWidthContext.Provider>
            )}
            {/* The simple mode has no Detection tab: its warnings show here. */}
            {group === 'calibration' && uiMode === 'simple' && (
              <DetectionSettings
                key={`detection-warning-${generation}`}
                deviceId={deviceId}
                debugView="raw"
                onDebugViewChange={setDebugView}
                previewing={false}
              />
            )}
            {group === 'calibration' && (
              <CalibrationSettings
                key={`calibration-${generation}`}
                targetId={targetId}
                revision={wizardVersions}
                onOrientation={(value) => setOrientation({ targetId, value })}
                onStored={reloadCalibration}
              />
            )}

            {vision && error && (
              <div className="settings-warning" role="alert">
                <AlertTriangle size={17} />
                <span>{error}</span>
              </div>
            )}
            {group === 'camera' && !loading && devices.length === 0 && (
              <div className="settings-empty">{t('camera.connectUvcCameraRescan')}</div>
            )}

            {group === 'camera' && selectedDevice?.available && (
              <>
                <CameraControls
                  key={`controls-${generation}`}
                  deviceId={selectedDevice.id}
                  onError={setError}
                />

                {sections.cameraDevice && (
                  <section className="settings-band modes-band">
                    <div className="settings-section-heading">
                      <span className="settings-section-icon">
                        <Camera size={17} />
                      </span>
                      <div>
                        <h2>{t('camera.captureMode')}</h2>
                      </div>
                    </div>
                    {!modes || !modeChoice ? (
                      <div className="settings-empty">
                        {t(modesFailed ? 'camera.couldNotReadModes' : 'camera.loadingCameraModes')}
                      </div>
                    ) : (
                      <div className="mode-picker-grid">
                        <label>
                          {t('camera.pixelFormat')}
                          <select
                            value={modeChoice.fourcc}
                            onChange={(event) => chooseFormat(event.target.value)}
                          >
                            {modes.formats.map((format) => (
                              <option key={format.fourcc} value={format.fourcc}>
                                {format.description} · {format.fourcc}
                              </option>
                            ))}
                          </select>
                        </label>
                        <label>
                          {t('camera.resolution')}
                          <select
                            value={`${modeChoice.width}x${modeChoice.height}`}
                            onChange={(event) => chooseSize(event.target.value)}
                          >
                            {(selectedFormat?.sizes ?? []).map((size) => (
                              <option
                                key={`${size.width}x${size.height}`}
                                value={`${size.width}x${size.height}`}
                              >
                                {size.width} × {size.height}
                              </option>
                            ))}
                          </select>
                        </label>
                        <label>
                          {t('camera.frameRate')}
                          <select
                            value={`${modeChoice.interval_numerator}/${modeChoice.interval_denominator}`}
                            onChange={(event) => chooseFrameRate(event.target.value)}
                          >
                            {(selectedSize?.frame_rates ?? []).map((rate) => (
                              <option
                                key={`${rate.interval_numerator}/${rate.interval_denominator}`}
                                value={`${rate.interval_numerator}/${rate.interval_denominator}`}
                              >
                                {t('camera.rateOption', {
                                  fps: rate.fps.toFixed(rate.fps % 1 === 0 ? 0 : 2),
                                  range: rate.range ? ` · ${rate.range}` : '',
                                })}
                              </option>
                            ))}
                          </select>
                        </label>
                        <BandwidthNote
                          rate={selectedRate}
                          usb={modes.usb}
                          onUse={(mode) => void applyMode(mode)}
                        />
                        <div className="active-mode-note">
                          {activeMode
                            ? t('camera.activeFps', {
                                fourcc: activeMode.fourcc,
                                width: activeMode.width,
                                height: activeMode.height,
                                value: (
                                  activeMode.interval_denominator / activeMode.interval_numerator
                                ).toFixed(1),
                              })
                            : t('camera.modeNotYetApplied')}
                        </div>
                      </div>
                    )}
                  </section>
                )}
              </>
            )}
            {group === 'camera' && <DeviceManager />}
            {group === 'sound' && <AudioSettings key={`audio-${generation}`} canTeach={sections.teach} />}
            {group === 'display' && <ScoringMetricsSettings />}
            {group === 'display' && <TraceSettings />}
            {group === 'library' && <ShooterProfiles />}
            {group === 'library' && <EquipmentProfiles />}
            {group === 'library' && <TargetLibrary />}
            {group === 'library' && <PresetLibrary />}
            {group === 'station' && <StationSettings />}
            {group === 'station' && sections.network && <NetworkSettings />}
            {group === 'station' && sections.network && <DataSettings />}
            {group === 'station' && <SettingsTransfer />}
          </div>
        </div>
      </div>
    </main>
  );
}
