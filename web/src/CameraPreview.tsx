import { useEffect, useRef, useState, type CSSProperties } from 'react';
import PreviewDebugOverlay, { type DebugView } from './PreviewDebugOverlay';
import { previewQuery, usePreviewLimits } from './previewLimits';
import {
  fetchCurrentCalibration,
  orientationOf,
  previewTransform,
  type PreviewOrientation,
} from './previewOrientation';

interface Props {
  deviceId: string;
  /** Debug overlay mode (FR-DET-012). `raw` opens no debug socket. */
  debugView: DebugView;
  /** The target of the calibrated centre crosshair. */
  targetId: string;
  alt: string;
  /**
   * Mounting orientation and roll of the frame (docs/10 §3). When it is
   * absent, the preview reads the current calibration version of the
   * target, as Settings → Calibration does.
   */
  orientation?: PreviewOrientation | null;
  /** Raw frame size, for the fit of a quarter turn. */
  frameSize?: { width: number; height: number } | null;
  /** The preview fills the screen or a window (FR-SET-013). */
  large?: boolean;
  onError?: () => void;
  /** The confidence of the newest fused circle, while the overlay runs. */
  onConfidence?: (confidence: number | null) => void;
}

/** The orientation of the current calibration version, when `enabled`. */
function useCurrentOrientation(targetId: string, enabled: boolean): PreviewOrientation | null {
  const [orientation, setOrientation] = useState<PreviewOrientation | null>(null);
  useEffect(() => {
    if (!enabled) return;
    let active = true;
    fetchCurrentCalibration(targetId)
      .then((current) => {
        if (active) setOrientation(orientationOf(current?.version ?? null));
      })
      // Without the calibration, the preview shows the raw frame.
      .catch(() => undefined);
    return () => {
      active = false;
    };
  }, [targetId, enabled]);
  return orientation;
}

/**
 * The MJPEG camera preview with its debug overlay. Camera settings and the
 * Coach camera panel use it (A2). While it is mounted, the station sends
 * the preview frames and, for a debug mode other than `raw`, the debug
 * data. At unmount it stops the image request and closes the debug
 * socket, so the station sends nothing more to this client (FR-COACH-002).
 * The image and the overlay turn together with the calibration
 * orientation and roll (docs/10 §3).
 */
export default function CameraPreview({
  deviceId,
  debugView,
  targetId,
  alt,
  orientation,
  frameSize,
  large = false,
  onError,
  onConfidence,
}: Props) {
  const current = useCurrentOrientation(targetId, orientation === undefined);
  const applied = orientation === undefined ? current : orientation;
  const transform = applied
    ? previewTransform(applied, frameSize?.width ?? 4, frameSize?.height ?? 3)
    : undefined;
  // The preview limits of this browser (FR-SET-001): a change opens a new stream.
  const limits = usePreviewLimits(large);
  const image = useRef<HTMLImageElement>(null);
  useEffect(() => {
    const element = image.current;
    // A removed element can keep its multipart request open. Removing the
    // source stops the request.
    return () => element?.removeAttribute('src');
  }, []);
  return (
    <div
      className="camera-preview-frame"
      style={
        {
          // The layout limits the height of the frame with its aspect ratio.
          '--preview-aspect': (frameSize?.width ?? 4) / (frameSize?.height ?? 3),
        } as CSSProperties
      }
    >
      {/* The oriented, roll-corrected frame (docs/10 §3): the image and its overlay turn together. */}
      <div className="camera-preview-oriented" style={transform ? { transform } : undefined}>
        <img
          ref={image}
          className="camera-preview-image"
          src={`/api/v1/devices/cameras/${encodeURIComponent(deviceId)}/preview${previewQuery(limits)}`}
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
