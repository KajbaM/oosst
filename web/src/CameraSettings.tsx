import { useEffect, useRef, useState } from 'react';
import { AlertTriangle, Camera, Crosshair, Maximize, Minimize, RefreshCw } from 'lucide-react';
import AudioSettings from './AudioSettings';
import CameraControls from './CameraControls';
import CameraDeviceBand from './CameraDeviceBand';
import CameraModePicker from './CameraModePicker';
import DetectionSettings from './DetectionSettings';
import SettingsForm from './SettingsForm';
import { FrameWidthContext } from './frameWidth';
import { useFullscreen } from './fullscreen';
import { useLatest } from './useLatest';
import { useLoad } from './useLoad';
import { useStateOf } from './useStateOf';
import { useD1Threshold, type D1Document } from './useD1Threshold';
import { PreviewWindowLink } from './PreviewPage';
import ScoreDisplaySettings from './ScoreDisplaySettings';
import TraceSettings from './TraceSettings';
import TrackingSettings from './TrackingSettings';
import ShooterProfiles from './ShooterProfiles';
import { useSettingsRevision } from './appSettings';
import EquipmentProfiles, { useCurrentEquipment } from './EquipmentProfiles';
import PresetLibrary from './PresetLibrary';
import StationSettings from './StationSettings';
import SettingsTransfer from './SettingsTransfer';
import DataSettings from './DataSettings';
import ScoringMetricsSettings from './ScoringMetricsSettings';
import TargetLibrary from './TargetLibrary';
import TargetTools from './TargetTools';
import CameraPreview from './CameraPreview';
import { PREVIEW_LIMIT_KEYS, PreviewLimitFields } from './previewLimits';
import { type DebugView } from './PreviewDebugOverlay';
import CalibrationSettings from './CalibrationSettings';
import CalibrationWizard from './CalibrationWizard';
import DeviceManager from './DeviceManager';
import NetworkSettings from './NetworkSettings';
import SettingsNav, { useSettingsGroup } from './SettingsNav';
import { settingsOfHiddenGroups } from './settingsGroups';
import { RadiusLimitsNote, useRadiusLimits } from './radiusLimits';
import { type PreviewOrientation } from './previewOrientation';
import { useEquipment } from './equipment';
import { errorMessage, requestJson } from './api';
import { performancePath, readPerformance, type PerformanceRead } from './cameraPerformance';
import type {
  CameraCalibration,
  CameraDevice,
  CameraModes,
  CameraModeSetting,
  CameraSettingsSnapshot,
} from './types';
import LiveFocusMeter from './FocusMeter';
import CameraPerformanceRow from './CameraPerformanceRow';
import { t } from './i18n';
import { AdvancedChangedNotice, UiModeSwitch, useHiddenSettings, useShowsAny, useUiMode } from './uiMode';
import { parsePlatform } from './platform';

const NO_DEVICES: CameraDevice[] = [];

/** The Settings parts that the role can use (FR-NET-003); the station checks each request. */
interface Props {
  sections?: { cameraDevice: boolean; network: boolean; wizard: boolean; teach: boolean };
  /** Opens the Live view, the next step after the calibration wizard. */
  onLive?: () => void;
  /** The target that the calibration is for (FR-SET-014). */
  target: string;
  onTarget: (targetId: string) => void;
}

/** A mode selection that waits for the end of the change before it. */
interface ModeChange {
  deviceId: string;
  mode: CameraModeSetting;
}

export default function CameraSettings({
  sections = { cameraDevice: true, network: true, wizard: true, teach: true },
  onLive,
  target,
  onTarget,
}: Props) {
  // A different current equipment profile holds other equip settings
  // (FR-PRO-002): the sections read them again when `generation` changes.
  const { generation } = useEquipment();
  const settingsRevision = useSettingsRevision();
  useCurrentEquipment(`${generation}:${settingsRevision}`);
  // FR-SET-013: the view shows one group at a time.
  const [group, selectGroup] = useSettingsGroup();
  // FR-UI-008: the simple mode hides the threshold and the debug view. The
  // caller puts the view in a `HiddenSettingsGroup`, which counts the
  // hidden settings of the selected group that are not the default.
  const [uiMode] = useUiMode();
  const [error, setError] = useState('');
  // Each rescan reads the cameras, their modes and the stored values again.
  const [scans, setScans] = useState(0);
  const revision = `${generation}:${scans}`;
  // The targets and the stored values show at once. The cameras can need
  // some seconds.
  const cameras = useLoad<CameraDevice[]>('/api/v1/devices/cameras', { revision });
  const devices = cameras.data ?? NO_DEVICES;
  const loading = cameras.pending;
  const targetList = useLoad<{ id: string; name: string }[]>('/api/v1/targets', { revision });
  const targets = targetList.data ?? [];
  // A client can delete the custom target of the last session.
  const targetId = targets.length && !targets.some((item) => item.id === target) ? targets[0].id : target;
  // The camera that the user selected on this page.
  const [chosenId, setChosenId] = useStateOf(revision, '');
  const stored = useLoad<CameraSettingsSnapshot>('/api/v1/settings', { revision: `${revision}:${chosenId}` });
  const savedSettings = stored.data;
  // The saved camera stays selected while it is not connected. Without a
  // saved camera, the page selects the first camera that is ready.
  const savedId = chosenId || savedSettings?.selected_device_id;
  const firstReady = devices.find((device) => device.available)?.id;
  const deviceId = savedId || (savedSettings && (firstReady ?? devices[0]?.id)) || '';
  const newDefault = savedSettings && !savedId && firstReady;
  useEffect(() => {
    if (!newDefault) return;
    requestJson<CameraSettingsSnapshot>('/api/v1/settings/camera', {
      method: 'PUT',
      body: JSON.stringify({ device_id: newDefault }),
    }).then(
      () => setChosenId(newDefault),
      (reason: unknown) => setError(errorMessage(reason)),
    );
  }, [newDefault, setChosenId]);
  // The camera back end names the adapter: V4L2, Media Foundation or the
  // simulator (NFR-PORT-001). An older station has no platform; the section
  // then names no back end.
  const info = useLoad<unknown>('/api/v1/info');
  const platform = info.data ? parsePlatform(info.data) : null;
  const nextMode = useRef<ModeChange | null>(null);
  const changingMode = useRef(false);
  const [previewing, setPreviewing] = useStateOf(deviceId, false);
  const previewBand = useRef<HTMLElement>(null);
  const fullscreen = useFullscreen(previewBand);
  const [debugView, setDebugView] = useState<DebugView>('raw');
  // D1 threshold settings live in the station settings document (A3). A
  // group without a tab in this mode still counts its changed settings (A10).
  const app = useLoad<D1Document>('/api/v1/settings/app', {
    revision: `${generation}:${settingsRevision}:${group}:${uiMode}`,
  });
  const [d1, changeD1] = useD1Threshold(app.data?.settings.d1 ?? null, generation, app.replace, setError);
  // The orientation that Settings → Calibration loaded, with its target. For
  // another target, or before the Calibration group opens, the preview reads
  // the current calibration itself.
  const [orientation, setOrientation] = useState<{ targetId: string; value: PreviewOrientation } | null>(
    null,
  );
  // The versions that the calibration wizard stored while this page is open.
  const [wizardVersions, setWizardVersions] = useState(0);
  const [wizardRuns, setWizardRuns] = useState(false);
  const selectedDevice = devices.find((device) => device.id === deviceId) ?? null;
  // The modes of another camera never show.
  const modeList = useLoad<CameraModes>(
    selectedDevice?.available
      ? `/api/v1/devices/cameras/${encodeURIComponent(selectedDevice.id)}/modes`
      : null,
    { revision },
  );
  const modes = modeList.data;
  // Without a saved mode, no capture opened the camera before.
  const savedMode = savedSettings?.modes[deviceId] ?? modes?.fallback_mode ?? null;
  const activeMode = savedMode && (modes?.start_mode ?? savedMode);
  // The settings in % of the image width use the width of this mode.
  const frameWidth = selectedDevice?.available ? (activeMode?.width ?? null) : null;
  const radiusLimits = useRadiusLimits(frameWidth);
  // The mode of a change that the station did not answer yet.
  const [nextChoice, setNextChoice] = useStateOf<CameraModeSetting | null>(deviceId, null);
  // A camera can answer after seconds, when the page shows another one.
  const page = useLatest({ deviceId, setNextChoice, changeModes: modeList.replace });
  const modeChoice = nextChoice ?? activeMode ?? modes?.start_mode ?? null;
  // A saved camera that is not connected keeps its scale lock.
  const calibration = savedSettings?.calibrations[`${deviceId}|${targetId}`] ?? null;
  const performance = useLoad<PerformanceRead | null>(
    previewing && deviceId ? performancePath(deviceId) : null,
    { read: readPerformance, pollMs: 1000 },
  );
  const pipelinePerformance = performance.data?.shown ?? null;
  const unavailable =
    selectedDevice && !selectedDevice.available
      ? (selectedDevice.diagnostic ?? t('camera.cameraUnavailable'))
      : null;
  const shownError =
    error ||
    (unavailable ??
      cameras.error ??
      stored.error ??
      targetList.error ??
      app.error ??
      modeList.error ??
      performance.error);
  /** Shows a calibration that the station stored for a camera and a target. */
  function showCalibration(key: string, value: CameraCalibration) {
    stored.replace((shown) => ({ ...shown, calibrations: { ...shown.calibrations, [key]: value } }));
  }

  function rescan() {
    setError('');
    setScans((count) => count + 1);
  }

  /** Selects a camera. The page keeps the former one when the station refuses the choice. */
  async function selectDevice(nextDeviceId: string) {
    setPreviewing(false);
    if (!nextDeviceId) return;
    try {
      await requestJson<CameraSettingsSnapshot>('/api/v1/settings/camera', {
        method: 'PUT',
        body: JSON.stringify({ device_id: nextDeviceId }),
      });
      setChosenId(nextDeviceId);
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
    if (!selectedDevice) return;
    setNextChoice(mode);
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
    try {
      const actual = await requestJson<CameraModeSetting>(
        `/api/v1/devices/cameras/${encodeURIComponent(deviceId)}/mode`,
        { method: 'PUT', body: JSON.stringify(mode) },
      );
      stored.replace((shown) => ({ ...shown, modes: { ...shown.modes, [deviceId]: actual } }));
      if (page.current.deviceId === deviceId) {
        page.current.changeModes((shown) => ({ ...shown, fallback_mode: null, start_mode: actual }));
        setError('');
      }
      // A running preview continues: the station keeps its stream.
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : t('camera.cameraModeCouldNot'));
    }
    // Without a newer selection, the page shows the mode of the camera again.
    if (page.current.deviceId === deviceId && !nextMode.current) page.current.setNextChoice(null);
  }

  // The camera, detection and calibration groups share the preview band.
  const vision = group === 'camera' || group === 'detection' || group === 'calibration';
  // FR-SET-001: the Camera page shows only the preview of the band. The target
  // detection, the scale lock and the zero are on the Detection page and on
  // the Calibration page.
  const noTargetTools = group === 'camera';
  // The running wizard has its own preview, and it does the work of the manual tools.
  const wizardShown = group === 'calibration' && wizardRuns;
  const previewShown = previewing && vision && !wizardShown && Boolean(selectedDevice?.available);
  const limitsShown = useShowsAny(PREVIEW_LIMIT_KEYS);
  const toolsShown = !noTargetTools || limitsShown || pipelinePerformance !== null;
  useHiddenSettings(
    ['d1.threshold_mode', 'd1.threshold'],
    vision && !noTargetTools && d1
      ? { d1: { threshold_mode: d1.threshold_mode, threshold: d1.threshold } }
      : null,
  );

  useHiddenSettings(settingsOfHiddenGroups(uiMode), app.data?.settings ?? null);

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
              <button className="button button-secondary" onClick={rescan} disabled={loading}>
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
            <CameraDeviceBand
              devices={devices}
              deviceId={deviceId}
              loading={loading}
              backend={platform?.camera_backend}
              onSelect={(id) => void selectDevice(id)}
            />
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
                radiusLimits={group === 'detection' && uiMode === 'advanced' ? radiusLimits : null}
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
                onTarget={onTarget}
                deviceId={selectedDevice?.available ? selectedDevice.id : ''}
                onVersion={() => {
                  setWizardVersions((count) => count + 1);
                  void stored.reload();
                }}
                onActive={setWizardRuns}
                onLive={onLive}
              />
            )}
            <section className="settings-band preview-tools" hidden={!vision || !toolsShown || wizardShown}>
              {group === 'calibration' && (
                <div className="settings-section-heading">
                  <span className="settings-section-icon">
                    <Crosshair size={17} />
                  </span>
                  <div>
                    <h2>{t('camera.scaleAndZero')}</h2>
                    <p>{t('camera.scaleAndZeroHelp')}</p>
                  </div>
                </div>
              )}
              {/* Hidden, not removed: the tools keep their state on the Camera page. */}
              <div hidden={noTargetTools}>
                <TargetTools
                  device={selectedDevice}
                  deviceId={deviceId}
                  targetId={targetId}
                  targets={targets}
                  onTarget={onTarget}
                  calibration={calibration}
                  revision={revision}
                  threshold={d1}
                  onThreshold={changeD1}
                  onCalibration={showCalibration}
                  onPreview={() => setPreviewing(true)}
                  onError={setError}
                />
              </div>
              <PreviewLimitFields />
              {pipelinePerformance && <CameraPerformanceRow performance={pipelinePerformance} />}
            </section>

            {group === 'detection' && (
              // The px hints of the settings in % of the image width use the
              // width of the active camera mode (FR-DET-008).
              <FrameWidthContext.Provider value={frameWidth}>
                <SettingsForm key={`search-${generation}`} group="search" />
                {uiMode === 'advanced' && <RadiusLimitsNote calibration={calibration} width={frameWidth} />}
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
                targets={targets}
                revision={wizardVersions}
                onOrientation={(value) => setOrientation({ targetId, value })}
                onStored={() => void stored.reload()}
              />
            )}

            {vision && shownError && (
              <div className="settings-warning" role="alert">
                <AlertTriangle size={17} />
                <span>{shownError}</span>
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
                  <CameraModePicker
                    modes={modes}
                    choice={modeChoice}
                    active={activeMode}
                    failed={Boolean(modeList.error)}
                    onMode={(mode) => void applyMode(mode)}
                  />
                )}
              </>
            )}
            {group === 'camera' && <DeviceManager canSelect={sections.cameraDevice} />}
            {group === 'sound' && <AudioSettings key={`audio-${generation}`} canTeach={sections.teach} />}
            {group === 'display' && <ScoreDisplaySettings />}
            {group === 'display' && <ScoringMetricsSettings />}
            {group === 'display' && <TraceSettings />}
            {group === 'library' && <ShooterProfiles />}
            {group === 'library' && <EquipmentProfiles />}
            {group === 'library' && <TargetLibrary />}
            {group === 'library' && <PresetLibrary />}
            {group === 'station' && (
              <StationSettings key={`station-${generation}`} owner={sections.network} />
            )}
            {group === 'station' && sections.network && <NetworkSettings key={`network-${generation}`} />}
            {group === 'station' && sections.network && <DataSettings />}
            {group === 'station' && <SettingsTransfer />}
          </div>
        </div>
      </div>
    </main>
  );
}
