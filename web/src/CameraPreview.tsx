import { useEffect, useRef } from 'react';
import PreviewDebugOverlay, { type DebugView } from './PreviewDebugOverlay';

interface Props {
  deviceId: string;
  /** Debug overlay mode (FR-DET-012). `raw` opens no debug socket. */
  debugView: DebugView;
  /** The target of the calibrated centre crosshair. */
  targetId: string;
  alt: string;
  /** CSS transform of the oriented, roll-corrected frame (docs/10 §3). */
  transform?: string;
  onError?: () => void;
  /** The confidence of the newest fused circle, while the overlay runs. */
  onConfidence?: (confidence: number | null) => void;
}

/**
 * The MJPEG camera preview with its debug overlay. Camera settings and the
 * Coach camera panel use it (A2). While it is mounted, the station sends
 * the preview frames and, for a debug mode other than `raw`, the debug
 * data. At unmount it stops the image request and closes the debug
 * socket, so the station sends nothing more to this client (FR-COACH-002).
 */
export default function CameraPreview({
  deviceId,
  debugView,
  targetId,
  alt,
  transform,
  onError,
  onConfidence,
}: Props) {
  const image = useRef<HTMLImageElement>(null);
  useEffect(() => {
    const element = image.current;
    // A removed element can keep its multipart request open. Removing the
    // source stops the request.
    return () => element?.removeAttribute('src');
  }, []);
  return (
    <div className="camera-preview-frame">
      {/* The oriented, roll-corrected frame (docs/10 §3): the image and its overlay turn together. */}
      <div className="camera-preview-oriented" style={transform ? { transform } : undefined}>
        <img
          ref={image}
          className="camera-preview-image"
          src={`/api/v1/devices/cameras/${encodeURIComponent(deviceId)}/preview`}
          alt={alt}
          onError={onError}
        />
        {debugView !== 'raw' && (
          <PreviewDebugOverlay view={debugView} targetId={targetId} onConfidence={onConfidence} />
        )}
      </div>
    </div>
  );
}
