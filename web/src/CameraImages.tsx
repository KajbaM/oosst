import { useState } from 'react';
import { Download, Trash2, Video } from 'lucide-react';
import { errorMessage, requestDelete, requestJson } from './api';
import { formatBytes } from './diagnostics';
import { downloadFromStation } from './download';
import { t, tCount } from './i18n';
import { useLoad } from './useLoad';

const PATH = '/api/v1/diagnostics/camera-images';
const POLL_MS = 500;

type Recording = { duration_s: number } & (
  | { state: 'none' | 'recording' }
  | { state: 'failed'; message: string }
  | {
      state: 'ready';
      recorded_s: number;
      frames: number;
      dropped_frames: number;
      size_limit: boolean;
      file_bytes: number;
    }
);

/**
 * The owner records the camera images for a problem report, and downloads
 * or deletes the file (FR-DATA-011).
 */
export default function CameraImages() {
  const { data, error, reload } = useLoad<Recording>(PATH, {
    pollMs: (shown) => (shown?.state === 'recording' ? POLL_MS : null),
  });
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function run(action: () => Promise<unknown>) {
    setBusy(true);
    setProblem(null);
    try {
      await action();
    } catch (reason) {
      setProblem(errorMessage(reason));
    }
    await reload();
    setBusy(false);
  }

  const recording = data?.state === 'recording';
  const shown = problem ?? error ?? (data?.state === 'failed' ? data.message : null);
  return (
    <section className="diag-section" aria-label={t('cameraImages.title')}>
      <header>
        <h2>{t('cameraImages.title')}</h2>
      </header>
      {data && <p className="diag-note">{t('cameraImages.purpose', { seconds: data.duration_s })}</p>}
      <p className="diag-note">{t('cameraImages.privacy')}</p>
      {shown && (
        <p className="settings-warning" role="alert">
          {shown}
        </p>
      )}
      <div role="status" className="diag-note">
        {recording && t('cameraImages.recording')}
        {data?.state === 'ready' && (
          <>
            {t('cameraImages.ready', {
              seconds: data.recorded_s.toFixed(1),
              frames: data.frames,
              size: formatBytes(data.file_bytes),
            })}
            {data.size_limit && ` ${t('cameraImages.sizeLimit')}`}
            {data.dropped_frames > 0 &&
              ` ${tCount('cameraImages.dropped', data.dropped_frames, { count: data.dropped_frames })}`}
          </>
        )}
      </div>
      <div className="diag-actions">
        <button
          className="button button-secondary"
          disabled={!data || recording || busy}
          onClick={() => void run(() => requestJson(PATH, { method: 'POST' }))}
        >
          <Video size={15} /> {t('cameraImages.start')}
        </button>
        {data?.state === 'ready' && (
          <>
            <button
              className="button button-secondary"
              disabled={busy}
              onClick={() => void run(() => downloadFromStation(`${PATH}/file`, {}))}
            >
              <Download size={15} /> {t('cameraImages.download')}
            </button>
            <button
              className="button button-secondary"
              disabled={busy}
              onClick={() => void run(() => requestDelete(PATH))}
            >
              <Trash2 size={15} /> {t('cameraImages.delete')}
            </button>
          </>
        )}
      </div>
    </section>
  );
}
