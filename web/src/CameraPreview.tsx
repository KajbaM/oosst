import { useEffect, useRef, type CSSProperties } from 'react';
import PreviewDebugOverlay, { type DebugView } from './PreviewDebugOverlay';
import { previewQuery, usePreviewLimits } from './previewLimits';
import {
  currentCalibrationPath,
  fetchCurrentCalibration,
  orientationOf,
  previewTransform,
  type PreviewOrientation,
} from './previewOrientation';
import { RadiusLimitsOverlay, type RadiusLimits } from './radiusLimits';
import { pictureView, readPreview } from './previewStream';
import { useLatest } from './useLatest';
import { useLoad } from './useLoad';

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
  /** The radius limits of the target search, drawn over the image (FR-DET-017). */
  radiusLimits?: RadiusLimits | null;
  /** The preview fills the screen or a window (FR-SET-013). */
  large?: boolean;
  /** The preview stopped. `reason` is the reason of the station, or empty when it gave none. */
  onError?: (reason: string) => void;
  /** The confidence of the newest fused circle, while the overlay runs. */
  onConfidence?: (confidence: number | null) => void;
}

/** The orientation of the current calibration version, when `enabled`. */
function useCurrentOrientation(targetId: string, enabled: boolean): PreviewOrientation | null {
  const { data, loading, error } = useLoad(enabled ? currentCalibrationPath(targetId) : null, {
    read: (_, signal) => fetchCurrentCalibration(targetId, signal),
  });
  // Without the calibration, the preview shows the raw frame.
  return enabled && !loading && error === null ? orientationOf(data?.version ?? null) : null;
}

/**
 * The MJPEG camera preview with its debug overlay. Camera settings and the
 * Coach camera panel use it (A2). While it is mounted, the station sends
 * the preview frames and, for a debug mode other than `raw`, the debug
 * data. At unmount it stops the stream request and closes the debug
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
  radiusLimits,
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
  const failed = useLatest(onError);
  const source = `/api/v1/devices/cameras/${encodeURIComponent(deviceId)}/preview${previewQuery(limits)}`;
  useEffect(() => {
    if (!image.current) return;
    // Not the source of the image: WebKit keeps that connection open after
    // the image is gone, and an image does not report a stream that breaks.
    const stream = new AbortController();
    const view = pictureView(image.current);
    void readPreview(source, stream.signal, view.show, (reason) => failed.current?.(reason));
    return () => {
      stream.abort();
      view.end();
    };
  }, [source, failed]);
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
        <img ref={image} className="camera-preview-image" data-source={source} alt={alt} />
        {debugView !== 'raw' && (
          <PreviewDebugOverlay view={debugView} targetId={targetId} onConfidence={onConfidence} />
        )}
        {radiusLimits && frameSize && <RadiusLimitsOverlay limits={radiusLimits} frameSize={frameSize} />}
      </div>
    </div>
  );
}
