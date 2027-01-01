import { useEffect, useRef, useState } from 'react';
import { ExternalLink, Maximize, Minimize } from 'lucide-react';
import { requestJson } from './api';
import CameraPreview from './CameraPreview';
import { useCameraPerformance, useCaptureRun } from './cameraPerformance';
import { FOCUS_POLL_MS, FocusMeter } from './FocusMeter';
import { useFullscreen } from './fullscreen';
import { t } from './i18n';
import { previewHref } from './previewWindow';
import type { CameraModes, CameraSettingsSnapshot } from './types';
import { RETRY_MS, useLoad } from './useLoad';
import './PreviewPage.css';

/** The link that opens the preview in its own window; without a popup it opens a tab. */
export function PreviewWindowLink({ deviceId, targetId }: { deviceId: string; targetId: string }) {
  const href = previewHref(deviceId, targetId);
  return (
    <a
      className="button button-secondary icon-button"
      href={href}
      target="oosst-preview"
      aria-label={t('preview.ownWindow')}
      title={t('preview.ownWindow')}
      onClick={(event) => {
        if (window.open(href, 'oosst-preview', 'popup,width=1000,height=860')) event.preventDefault();
      }}
    >
      <ExternalLink size={15} />
    </a>
  );
}

/** The selected camera with the size of its frames. */
interface Source {
  deviceId: string | null;
  frameSize: { width: number; height: number } | null;
}

async function loadSource(path: string, signal: AbortSignal, wanted: string | null): Promise<Source> {
  const settings = await requestJson<CameraSettingsSnapshot>(path, { signal });
  const deviceId = wanted ?? settings.selected_device_id;
  if (!deviceId) return { deviceId: null, frameSize: null };
  const modes = await requestJson<CameraModes>(
    `/api/v1/devices/cameras/${encodeURIComponent(deviceId)}/modes`,
    { signal },
  );
  return { deviceId, frameSize: modes.start_mode ?? settings.modes[deviceId] ?? null };
}

/**
 * The camera preview with the focus bar in its own window (FR-SET-013,
 * docs/13 §7.1), for example on a second screen or on a phone next to the
 * gun. `?camera=` and `?target=` select the camera and the target. Without
 * them, the page shows the selected camera of the station.
 */
export default function PreviewPage() {
  const [query] = useState(() => new URLSearchParams(window.location.search));
  // The camera starts again for a new mode, which can have another size.
  const [run, setRun] = useState<number>();
  const load = useLoad('/api/v1/settings', {
    revision: run,
    read: (path, signal) => loadSource(path, signal, query.get('camera')),
    // The user can select the camera in the other window.
    pollMs: (shown) => (shown && !shown.deviceId ? RETRY_MS : null),
  });
  const source = load.data;
  const [previewError, setPreviewError] = useState('');
  const error = load.error ?? previewError;
  const page = useRef<HTMLElement>(null);
  const fullscreen = useFullscreen(page);
  useEffect(() => {
    document.title = t('preview.windowTitle');
  }, []);
  const performance = useCameraPerformance(source ? source.deviceId : null, FOCUS_POLL_MS);
  const newest = useCaptureRun(performance);
  if (newest !== run) setRun(newest);
  return (
    <main className="preview-page" ref={page} aria-label={t('preview.windowTitle')}>
      {error !== '' ? (
        <div className="preview-page-message" role="alert">
          <p>{error}</p>
          <button
            type="button"
            className="button button-secondary"
            onClick={() => {
              setPreviewError('');
              void load.reload();
            }}
          >
            {t('preview.tryAgain')}
          </button>
        </div>
      ) : source && !source.deviceId ? (
        <p className="preview-page-message">{t('preview.noCamera')}</p>
      ) : (
        source?.deviceId && (
          <>
            <CameraPreview
              large
              deviceId={source.deviceId}
              debugView="raw"
              targetId={query.get('target') ?? 'issf_10m_air_pistol'}
              alt={t('camera.liveFrameSelectedCamera')}
              frameSize={source.frameSize}
              onError={(error) =>
                setPreviewError(error ? t('readiness.camera.error', { error }) : t('preview.failed'))
              }
            />
            <div className="preview-page-bar">
              <FocusMeter key={run} quality={performance?.image_quality} />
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
            </div>
          </>
        )
      )}
    </main>
  );
}
