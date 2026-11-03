import { useEffect, useRef, useState } from 'react';
import { AlertTriangle, Camera, Crosshair, RefreshCw, SlidersHorizontal } from 'lucide-react';
import AudioSettings from './AudioSettings';
import TraceSettings from './TraceSettings';
import TrackingSettings from './TrackingSettings';
import { requestJson } from './api';
import type {
  CameraCalibration,
  CameraControl,
  CameraDevice,
  CameraDetection,
  CameraModes,
  CameraModeSetting,
  CameraPerformance,
  CameraSettingsSnapshot,
} from './types';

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

export default function CameraSettings() {
  const [devices, setDevices] = useState<CameraDevice[]>([]);
  const [targets, setTargets] = useState<{ id: string; name: string }[]>([]);
  const [deviceId, setDeviceId] = useState('');
  const [targetId, setTargetId] = useState('issf_10m_air_pistol');
  const [savedSettings, setSavedSettings] = useState<CameraSettingsSnapshot | null>(null);
  const [controls, setControls] = useState<CameraControl[]>([]);
  const [modes, setModes] = useState<CameraModes | null>(null);
  const [modeChoice, setModeChoice] = useState<CameraModeSetting | null>(null);
  const [activeMode, setActiveMode] = useState<CameraModeSetting | null>(null);
  const [loading, setLoading] = useState(true);
  const [previewing, setPreviewing] = useState(false);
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
  const [error, setError] = useState('');
  const controlTimers = useRef(new Map<string, number>());
  const selectedDevice = devices.find((device) => device.id === deviceId) ?? null;
  const selectedFormat = modes?.formats.find((format) => format.fourcc === modeChoice?.fourcc) ?? null;
  const selectedSize =
    selectedFormat?.sizes.find(
      (size) => size.width === modeChoice?.width && size.height === modeChoice?.height,
    ) ?? null;

  async function loadDevices() {
    setLoading(true);
    setError('');
    try {
      const [availableDevices, savedSettings, targetOptions] = await Promise.all([
        requestJson<CameraDevice[]>('/api/v1/devices/cameras'),
        requestJson<CameraSettingsSnapshot>('/api/v1/settings'),
        requestJson<{ id: string; name: string }[]>('/api/v1/targets'),
      ]);
      setDevices(availableDevices);
      setTargets(targetOptions);
      setSavedSettings(savedSettings);
      const preferredId = savedSettings.selected_device_id;
      const selectedId =
        preferredId && availableDevices.some((device) => device.id === preferredId && device.available)
          ? preferredId
          : (availableDevices.find((device) => device.available)?.id ?? availableDevices[0]?.id ?? '');
      setDeviceId(selectedId);
      if (
        selectedId &&
        selectedId !== preferredId &&
        availableDevices.some((device) => device.id === selectedId && device.available)
      ) {
        await requestJson<CameraSettingsSnapshot>('/api/v1/settings/camera', {
          method: 'PUT',
          body: JSON.stringify({ device_id: selectedId }),
        });
      }
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : 'Could not enumerate cameras.');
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
        setError(reason instanceof Error ? reason.message : 'Detection settings are unavailable.'),
      );
  }, []);

  function saveD1(patch: { threshold?: number; threshold_mode?: ThresholdMode }) {
    void requestJson('/api/v1/settings/app', { method: 'PATCH', body: JSON.stringify({ d1: patch }) }).catch(
      (reason: unknown) =>
        setError(reason instanceof Error ? reason.message : 'Detection settings could not be saved.'),
    );
  }

  useEffect(() => {
    void loadDevices();
    const timers = controlTimers.current;
    return () => {
      for (const timer of timers.values()) window.clearTimeout(timer);
      timers.clear();
    };
  }, []);

  useEffect(() => {
    if (!selectedDevice) {
      setControls([]);
      setModes(null);
      return;
    }
    if (!selectedDevice.available) {
      setControls([]);
      setModes(null);
      setError(selectedDevice.diagnostic ?? 'Camera is unavailable.');
      return;
    }
    let active = true;
    setError('');
    const encodedId = encodeURIComponent(selectedDevice.id);
    void Promise.all([
      requestJson<CameraControl[]>(`/api/v1/devices/cameras/${encodedId}/controls`),
      requestJson<CameraModes>(`/api/v1/devices/cameras/${encodedId}/modes`),
      requestJson<CameraSettingsSnapshot>('/api/v1/settings'),
    ])
      .then(([cameraControls, cameraModes, savedSettings]) => {
        if (!active) return;
        setControls(cameraControls);
        setModes(cameraModes);
        setSavedSettings(savedSettings);
        const selectedMode = savedSettings.modes[selectedDevice.id] ?? preferredMode(cameraModes);
        setModeChoice(selectedMode);
        setActiveMode(savedSettings.modes[selectedDevice.id] ?? null);
      })
      .catch((reason: unknown) => {
        if (active) setError(reason instanceof Error ? reason.message : 'Could not read camera settings.');
      });
    return () => {
      active = false;
    };
  }, [selectedDevice]);

  useEffect(() => {
    const selectedCalibration =
      selectedDevice && savedSettings
        ? (savedSettings.calibrations[`${selectedDevice.id}|${targetId}`] ?? null)
        : null;
    setCalibration(selectedCalibration);
    setZeroX(String(selectedCalibration?.zero_x_mm ?? 0));
    setZeroY(String(selectedCalibration?.zero_y_mm ?? 0));
  }, [savedSettings, selectedDevice, targetId]);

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
        if (active) setError(reason instanceof Error ? reason.message : 'Camera performance is unavailable.');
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

  async function applyControl(controlId: string, value: number | boolean) {
    if (!selectedDevice) return;
    try {
      const readBack = await requestJson<number | boolean>(
        `/api/v1/devices/cameras/${encodeURIComponent(selectedDevice.id)}/controls/${controlId}`,
        { method: 'PUT', body: JSON.stringify({ value }) },
      );
      setControls((current) =>
        current.map((control) => (control.id === controlId ? { ...control, current: readBack } : control)),
      );
      setError('');
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : 'The camera did not apply that value.');
    }
  }

  async function selectDevice(nextDeviceId: string) {
    setDeviceId(nextDeviceId);
    setPreviewing(false);
    if (!nextDeviceId) return;
    try {
      await requestJson<CameraSettingsSnapshot>('/api/v1/settings/camera', {
        method: 'PUT',
        body: JSON.stringify({ device_id: nextDeviceId }),
      });
      setError('');
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : 'Could not save the selected camera.');
    }
  }

  async function applyMode() {
    if (!selectedDevice || !modeChoice) return;
    try {
      const actual = await requestJson<CameraModeSetting>(
        `/api/v1/devices/cameras/${encodeURIComponent(selectedDevice.id)}/mode`,
        { method: 'PUT', body: JSON.stringify(modeChoice) },
      );
      setModeChoice(actual);
      setActiveMode(actual);
      setError('');
      setPreviewing(false);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : 'Camera mode could not be applied.');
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
      setDetection(result);
      setPreviewing(true);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : 'Camera target detection failed.');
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
      setCalibration(result);
      setSavedSettings((current) =>
        current
          ? {
              ...current,
              calibrations: { ...current.calibrations, [`${selectedDevice.id}|${targetId}`]: result },
            }
          : current,
      );
      setPreviewing(true);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : 'Scale lock failed.');
    } finally {
      setDetecting(false);
    }
  }

  async function saveZero() {
    if (!selectedDevice || !calibration) return;
    const zeroXmm = Number(zeroX);
    const zeroYmm = Number(zeroY);
    if (!Number.isFinite(zeroXmm) || !Number.isFinite(zeroYmm)) {
      setError('Zero offsets must be valid numbers.');
      return;
    }
    try {
      const updated = await requestJson<CameraCalibration>(
        `/api/v1/devices/cameras/${encodeURIComponent(selectedDevice.id)}/calibration/zero`,
        {
          method: 'PUT',
          body: JSON.stringify({ target_id: targetId, zero_x_mm: zeroXmm, zero_y_mm: zeroYmm }),
        },
      );
      setCalibration(updated);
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
      setError(reason instanceof Error ? reason.message : 'Could not save zero offsets.');
    }
  }

  function chooseFormat(fourcc: string) {
    const format = modes?.formats.find((candidate) => candidate.fourcc === fourcc);
    const size =
      format?.sizes.find((candidate) => candidate.width === 640 && candidate.height === 480) ??
      format?.sizes[0];
    const rate = size?.frame_rates[0];
    if (!format || !size || !rate) return;
    setModeChoice({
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
    setModeChoice({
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
      setModeChoice({
        ...modeChoice,
        interval_numerator: rate.interval_numerator,
        interval_denominator: rate.interval_denominator,
      });
    }
  }

  function scheduleControl(controlId: string, value: number | boolean) {
    const previous = controlTimers.current.get(controlId);
    if (previous !== undefined) window.clearTimeout(previous);
    const timer = window.setTimeout(() => {
      controlTimers.current.delete(controlId);
      void applyControl(controlId, value);
    }, 180);
    controlTimers.current.set(controlId, timer);
  }

  function updateDraft(controlId: string, value: number | boolean) {
    setControls((current) =>
      current.map((control) => (control.id === controlId ? { ...control, current: value } : control)),
    );
    scheduleControl(controlId, value);
  }

  return (
    <main className="settings-page">
      <header className="settings-page-heading">
        <div>
          <span className="eyebrow">DEVICE CONFIGURATION</span>
          <h1>Camera setup</h1>
          <p>Driver settings are read from the selected camera and applied directly.</p>
        </div>
        <button className="button button-secondary" onClick={() => void loadDevices()} disabled={loading}>
          <RefreshCw size={15} className={loading ? 'spinning' : ''} /> Rescan devices
        </button>
      </header>

      <TraceSettings />
      <TrackingSettings />
      <section className="settings-band">
        <div className="settings-section-heading">
          <span className="settings-section-icon">
            <Camera size={17} />
          </span>
          <div>
            <span className="eyebrow">VIDEO4LINUX</span>
            <h2>Camera device</h2>
          </div>
        </div>
        <div className="device-picker-row">
          <label className="settings-label" htmlFor="camera-device">
            Device
          </label>
          <select
            id="camera-device"
            value={deviceId}
            onChange={(event) => void selectDevice(event.target.value)}
            disabled={loading || devices.length === 0}
          >
            {devices.length === 0 && <option value="">No V4L2 devices found</option>}
            {devices.map((device) => (
              <option key={device.id} value={device.id} disabled={!device.available}>
                {device.name} · {device.id}
                {device.available ? '' : ' · unavailable'}
              </option>
            ))}
          </select>
          {selectedDevice && (
            <span className={`device-state ${selectedDevice.available ? 'device-state-ready' : ''}`}>
              {selectedDevice.available ? 'READY' : 'ACCESS REQUIRED'}
            </span>
          )}
        </div>
        {selectedDevice && (
          <div className="device-detail-row">
            <span>{selectedDevice.path}</span>
            <span>{selectedDevice.driver ?? 'V4L2'}</span>
            <span>{selectedDevice.bus ?? 'Bus details unavailable'}</span>
          </div>
        )}
      </section>

      <section className="settings-band preview-band">
        <div className="settings-section-heading">
          <span className="settings-section-icon">
            <Camera size={17} />
          </span>
          <div>
            <span className="eyebrow">LIVE INPUT</span>
            <h2>Camera preview</h2>
          </div>
          <label className="detection-threshold">
            Threshold
            <select
              aria-label="Threshold mode"
              value={thresholdMode ?? ''}
              disabled={thresholdMode === null}
              onChange={(event) => {
                const mode = event.target.value as ThresholdMode;
                setThresholdMode(mode);
                saveD1({ threshold_mode: mode });
              }}
            >
              <option value="otsu">Automatic</option>
              <option value="adaptive">Adaptive (uneven light)</option>
              <option value="fixed">Fixed</option>
            </select>
            <input
              type="range"
              aria-label="Dark threshold"
              min="1"
              max="254"
              value={threshold ?? 0}
              disabled={thresholdMode !== 'fixed' || threshold === null}
              title={thresholdMode === 'fixed' ? undefined : 'Used only in Fixed mode'}
              onChange={(event) => {
                const value = Number(event.target.value);
                setThreshold(value);
                window.clearTimeout(thresholdTimer.current);
                thresholdTimer.current = window.setTimeout(() => saveD1({ threshold: value }), 250);
              }}
            />
            <output>{thresholdMode === 'fixed' ? threshold : 'auto'}</output>
          </label>
          <button
            className="button button-secondary"
            onClick={() => void checkTarget()}
            disabled={!selectedDevice?.available || detecting}
          >
            <Crosshair size={15} /> {detecting ? 'Checking…' : 'Find target'}
          </button>
          <button
            className="button button-secondary preview-toggle"
            onClick={() => setPreviewing((current) => !current)}
            disabled={!selectedDevice?.available}
          >
            <Camera size={15} /> {previewing ? 'Stop preview' : 'Start preview'}
          </button>
        </div>
        {previewing && selectedDevice?.available ? (
          <img
            className="camera-preview-image"
            src={`/api/v1/devices/cameras/${encodeURIComponent(selectedDevice.id)}/preview`}
            alt="Live frame from the selected camera"
            onError={() => setError('Camera preview failed. Check the selected mode and device access.')}
          />
        ) : (
          <div className="camera-preview-empty">
            Preview is off. Starting it briefly opens the selected V4L2 camera.
          </div>
        )}
        {pipelinePerformance && (
          <div
            className="device-detail-row camera-performance"
            role="status"
            aria-label="Camera pipeline performance"
          >
            <span>Capture {pipelinePerformance.capture_fps.toFixed(1)} fps</span>
            <span>Vision {pipelinePerformance.processing_fps.toFixed(1)} fps</span>
            <span>Preview {pipelinePerformance.preview_fps.toFixed(1)} fps</span>
            <span>Vision {(pipelinePerformance.processing_mean_us / 1000).toFixed(2)} ms/frame</span>
            <span>Driver gaps {pipelinePerformance.driver_gaps}</span>
            <span>Pipeline drops {pipelinePerformance.pipeline_drops}</span>
            <span>Decode errors {pipelinePerformance.decode_errors}</span>
          </div>
        )}
        <div className={`detection-result ${detection?.found ? 'detection-found' : ''}`} role="status">
          {!detection
            ? 'Target detection has not been run.'
            : detection.found
              ? `Dark circle · center ${detection.center_x_px.toFixed(1)}, ${detection.center_y_px.toFixed(1)} px · diameter ${(detection.radius_px * 2).toFixed(0)} px · ${(detection.confidence * 100).toFixed(0)}% confidence${detection.confidence < 0.5 ? ' · below tracking gate' : detection.radius_px * 2 < 60 || detection.radius_px * 2 > 250 ? ' · outside recommended 60–250 px' : ''}`
              : 'No round dark target found. Adjust lighting or threshold and try again.'}
        </div>
        <div className="scale-lock-row">
          <label htmlFor="scale-target">ISSF target</label>
          <select id="scale-target" value={targetId} onChange={(event) => setTargetId(event.target.value)}>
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
            <Crosshair size={15} /> Lock scale
          </button>
          <span className="scale-lock-value">
            {calibration
              ? `${calibration.px_per_nominal_mm.toFixed(3)} px/mm · ${calibration.image_width}×${calibration.image_height}`
              : 'Scale not locked'}
          </span>
        </div>
        {calibration && (
          <div className="zero-offset-row">
            <label>
              Zero X (mm)
              <input
                type="number"
                min="-500"
                max="500"
                step="0.1"
                value={zeroX}
                onChange={(event) => setZeroX(event.target.value)}
              />
            </label>
            <label>
              Zero Y (mm)
              <input
                type="number"
                min="-500"
                max="500"
                step="0.1"
                value={zeroY}
                onChange={(event) => setZeroY(event.target.value)}
              />
            </label>
            <button className="button button-secondary" onClick={() => void saveZero()}>
              Apply zero
            </button>
          </div>
        )}
        {calibration?.quality_warning && (
          <div className="calibration-warning">
            <AlertTriangle size={14} /> {calibration.quality_warning}
          </div>
        )}
      </section>

      {error && (
        <div className="settings-warning" role="alert">
          <AlertTriangle size={17} />
          <span>{error}</span>
        </div>
      )}
      {!loading && devices.length === 0 && (
        <div className="settings-empty">Connect a UVC camera and rescan devices.</div>
      )}

      {selectedDevice?.available && (
        <>
          <section className="settings-band">
            <div className="settings-section-heading">
              <span className="settings-section-icon">
                <SlidersHorizontal size={17} />
              </span>
              <div>
                <span className="eyebrow">LIVE READ-BACK</span>
                <h2>Camera controls</h2>
              </div>
              <span className="settings-count">{controls.length} CONTROLS</span>
            </div>
            {controls.length === 0 ? (
              <div className="settings-empty">This camera exposes no adjustable controls.</div>
            ) : (
              <div className="controls-list">
                {controls.map((control) => {
                  const disabled =
                    control.read_only ||
                    control.inactive ||
                    control.grabbed ||
                    control.kind === 'unsupported' ||
                    control.kind === 'button';
                  const numericValue =
                    typeof control.current === 'number' ? control.current : control.default;
                  return (
                    <div className="control-row" key={control.id}>
                      <div className="control-name">
                        <strong>{control.name}</strong>
                        <span>
                          {control.kind.replace('_', ' ').toUpperCase()} · {control.id}
                        </span>
                        {control.reapply_error && (
                          <span className="control-error">
                            Saved value not applied: {control.reapply_error}
                          </span>
                        )}
                      </div>
                      <div className="control-editor">
                        {control.kind === 'bool' ? (
                          <label className="toggle-control">
                            <input
                              type="checkbox"
                              checked={control.current === true}
                              disabled={disabled}
                              onChange={(event) => updateDraft(control.id, event.target.checked)}
                            />
                            <span>{control.current === true ? 'On' : 'Off'}</span>
                          </label>
                        ) : control.kind === 'menu' || control.kind === 'int_menu' ? (
                          <select
                            value={String(numericValue)}
                            disabled={disabled}
                            onChange={(event) => updateDraft(control.id, Number(event.target.value))}
                          >
                            {(control.menu ?? []).map((item) => {
                              const [value, ...label] = item.split(':');
                              return (
                                <option key={value} value={value}>
                                  {label.join(':').trim()}
                                </option>
                              );
                            })}
                          </select>
                        ) : control.kind === 'unsupported' || control.kind === 'button' ? (
                          <span className="unsupported-control">Not editable with this driver</span>
                        ) : (
                          <div className="range-editor">
                            <input
                              type="range"
                              min={control.minimum}
                              max={control.maximum}
                              step={Math.max(control.step, 1)}
                              value={numericValue}
                              disabled={disabled}
                              onChange={(event) => updateDraft(control.id, Number(event.target.value))}
                            />
                            <input
                              className="numeric-control"
                              type="number"
                              min={control.minimum}
                              max={control.maximum}
                              step={Math.max(control.step, 1)}
                              value={numericValue}
                              disabled={disabled}
                              onChange={(event) => updateDraft(control.id, Number(event.target.value))}
                            />
                            <button
                              className="reset-control"
                              title={`Reset to ${control.default}`}
                              aria-label={`Reset ${control.name}`}
                              disabled={disabled}
                              onClick={() => updateDraft(control.id, control.default)}
                            >
                              Reset
                            </button>
                          </div>
                        )}
                      </div>
                      <div className="control-range">
                        {control.kind === 'bool' || control.kind === 'menu' || control.kind === 'int_menu'
                          ? ''
                          : `${control.minimum} – ${control.maximum} · default ${control.default}`}
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </section>

          <section className="settings-band modes-band">
            <div className="settings-section-heading">
              <span className="settings-section-icon">
                <Camera size={17} />
              </span>
              <div>
                <span className="eyebrow">DRIVER ENUMERATION</span>
                <h2>Capture mode</h2>
              </div>
              <button
                className="button button-primary mode-apply"
                disabled={!modeChoice || !modes}
                onClick={() => void applyMode()}
              >
                Apply mode
              </button>
            </div>
            {!modes || !modeChoice ? (
              <div className="settings-empty">Loading camera modes...</div>
            ) : (
              <div className="mode-picker-grid">
                <label>
                  Pixel format
                  <select value={modeChoice.fourcc} onChange={(event) => chooseFormat(event.target.value)}>
                    {modes.formats.map((format) => (
                      <option key={format.fourcc} value={format.fourcc}>
                        {format.description} · {format.fourcc}
                      </option>
                    ))}
                  </select>
                </label>
                <label>
                  Resolution
                  <select
                    value={`${modeChoice.width}x${modeChoice.height}`}
                    onChange={(event) => chooseSize(event.target.value)}
                  >
                    {(selectedFormat?.sizes ?? []).map((size) => (
                      <option key={`${size.width}x${size.height}`} value={`${size.width}x${size.height}`}>
                        {size.width} × {size.height}
                      </option>
                    ))}
                  </select>
                </label>
                <label>
                  Frame rate
                  <select
                    value={`${modeChoice.interval_numerator}/${modeChoice.interval_denominator}`}
                    onChange={(event) => chooseFrameRate(event.target.value)}
                  >
                    {(selectedSize?.frame_rates ?? []).map((rate) => (
                      <option
                        key={`${rate.interval_numerator}/${rate.interval_denominator}`}
                        value={`${rate.interval_numerator}/${rate.interval_denominator}`}
                      >
                        {rate.fps.toFixed(rate.fps % 1 === 0 ? 0 : 2)} fps
                        {rate.range ? ` · ${rate.range}` : ''}
                      </option>
                    ))}
                  </select>
                </label>
                <div className="active-mode-note">
                  {activeMode
                    ? `Active: ${activeMode.fourcc} ${activeMode.width}×${activeMode.height} · ${(activeMode.interval_denominator / activeMode.interval_numerator).toFixed(1)} fps`
                    : 'Mode not yet applied'}
                </div>
              </div>
            )}
          </section>
        </>
      )}
      <AudioSettings />
    </main>
  );
}
