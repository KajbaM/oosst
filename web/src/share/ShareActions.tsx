import type { RefObject } from 'react';
import { Download, Share2 } from 'lucide-react';
import { errorMessage } from '../api';
import { download } from '../download';
import { t } from '../i18n';

/**
 * The buttons of an image dialog: save the image, or give it to another app
 * of this device. The station sends the image nowhere (A14).
 */
export default function ShareActions({
  canvas,
  name,
  ready,
  onError,
  onClose,
}: {
  canvas: RefObject<HTMLCanvasElement | null>;
  /** The file name of the image. */
  name: string;
  ready: boolean;
  /** Gets the error, or an empty text at a new try. */
  onError: (message: string) => void;
  onClose: () => void;
}) {
  async function image(): Promise<Blob> {
    const blob = await new Promise<Blob | null>((resolve) =>
      canvas.current ? canvas.current.toBlob(resolve, 'image/png') : resolve(null),
    );
    if (!blob) throw new Error(t('share.failed'));
    return blob;
  }
  const act = (action: (blob: Blob) => Promise<void> | void) => {
    onError('');
    image()
      .then(action)
      .catch((reason: unknown) => {
        // The user closed the list of apps.
        if (reason instanceof DOMException && reason.name === 'AbortError') return;
        onError(errorMessage(reason));
      });
  };
  // Only a page of this computer or with HTTPS can give a file to an app.
  const canSend =
    typeof navigator.canShare === 'function' &&
    navigator.canShare({ files: [new File([], name, { type: 'image/png' })] });
  return (
    <div className="dialog-actions">
      <button type="button" className="button button-secondary" onClick={onClose}>
        {t('share.close')}
      </button>
      {canSend && (
        <button
          type="button"
          className="button button-secondary"
          disabled={!ready}
          onClick={() =>
            act((blob) => navigator.share({ files: [new File([blob], name, { type: 'image/png' })] }))
          }
        >
          <Share2 size={15} /> {t('share.send')}
        </button>
      )}
      <button
        type="button"
        className="button button-primary"
        disabled={!ready}
        onClick={() => act((blob) => download(name, blob))}
      >
        <Download size={15} /> {t('share.save')}
      </button>
    </div>
  );
}
