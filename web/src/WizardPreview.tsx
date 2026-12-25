import { useState } from 'react';
import CameraPreview from './CameraPreview';
import { t } from './i18n';

/**
 * The live frame next to the wizard steps (FR-CAL-007). `CameraPreview`
 * stops its stream when the wizard ends. A stream that stays open takes one
 * of the few connections of the browser and a preview place of the station
 * (NFR-REL-016). The wizard measures the orientation, so the frame is raw.
 */
export default function WizardPreview({ deviceId, targetId }: { deviceId: string; targetId: string }) {
  const [error, setError] = useState('');
  if (error !== '')
    return (
      <figcaption role="alert">
        <p>{error}</p>
        <button type="button" className="button button-secondary" onClick={() => setError('')}>
          {t('preview.tryAgain')}
        </button>
      </figcaption>
    );
  return (
    <CameraPreview
      deviceId={deviceId}
      debugView="raw"
      targetId={targetId}
      alt={t('wizard.previewAlt')}
      orientation={null}
      onError={(reason) =>
        setError(reason ? t('readiness.camera.error', { error: reason }) : t('preview.failed'))
      }
    />
  );
}
