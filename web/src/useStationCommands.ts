import { useMemo, type RefObject } from 'react';
import { requestJson } from './api';
import { t } from './i18n';
import type { LiveStation } from './liveStation';
import type { CameraSettingsSnapshot, Shot, Snapshot } from './types';
import { useLatest } from './useLatest';

/** The commands of the page to the station (docs/17 §2). A failed command shows its reason with `setError`. */
export function useStationCommands({
  station,
  targetId,
  targetName,
  setError,
}: {
  station: RefObject<LiveStation | null>;
  targetId: string;
  targetName: string;
  setError: (text: string) => void;
}) {
  async function command(name: string, args: Record<string, unknown> = {}) {
    setError('');
    try {
      const sessionData = await requestJson<Snapshot>('/api/v1/session/action', {
        method: 'POST',
        body: JSON.stringify({ name, args }),
      });
      station.current?.accept(sessionData);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : t('app.stationCommandFailed'));
    }
  }

  // Stable callback so the memoised shot table does not re-render per frame.
  const commandRef = useLatest(command);
  const editShot = useMemo(
    () => (name: 'shot.delete' | 'shot.restore', shotId: number) =>
      void commandRef.current(name, { shot_id: shotId }),
    [commandRef],
  );
  const excludeShot = useMemo(
    () => (shot: Shot, excluded: boolean) =>
      void commandRef.current(excluded ? 'shot.exclude' : 'shot.include', {
        shot_id: shot.id ?? shot.number - 1,
      }),
    [commandRef],
  );

  async function recordCameraShot() {
    setError('');
    try {
      const settings = await requestJson<CameraSettingsSnapshot>('/api/v1/settings');
      const cameraId = settings.selected_device_id;
      if (!cameraId) throw new Error(t('app.selectCameraSettingsFirst'));
      if (!settings.calibrations[`${cameraId}|${targetId}`]) {
        throw new Error(t('app.lockCameraScaleSettings', { targetName }));
      }
      const sessionData = await requestJson<Snapshot>('/api/v1/session/camera-shot', {
        method: 'POST',
        body: JSON.stringify({}),
      });
      station.current?.accept(sessionData);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : t('app.cameraShotCaptureFailed'));
    }
  }

  /** A command of a Coach panel. It fails when the station is not connected. */
  const sendCommand = (name: string, args: Record<string, unknown>) =>
    station.current
      ? station.current.stream.command(name, args)
      : Promise.reject(new Error(t('app.stationNotConnected')));

  return { command, editShot, excludeShot, recordCameraShot, sendCommand };
}
