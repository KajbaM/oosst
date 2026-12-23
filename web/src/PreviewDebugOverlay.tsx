import { useEffect, useState } from 'react';
import { PROTOCOL, stationSocketUrl } from './stream';
import { t } from './i18n';
import { useLatest } from './useLatest';

/** Debug view modes of the camera preview (docs/08 §8.2, FR-DET-012). */
export const DEBUG_VIEWS = [
  { value: 'raw', label: t('preview.imageOnly') },
  { value: 'roi', label: t('preview.roiCandidates') },
  { value: 'edges+fit', label: t('preview.edgesFit') },
  { value: 'mask', label: t('preview.thresholdMask') },
  { value: 'all', label: t('preview.all') },
] as const;
export type DebugView = (typeof DEBUG_VIEWS)[number]['value'];

interface Roi {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
}
interface Circle {
  u: number;
  v: number;
  r: number;
}
/** The fused circle has the detection confidence in [0, 1] (docs/17 §3.5.3). */
interface FusedCircle extends Circle {
  confidence?: number;
}
interface Mask {
  roi: Roi;
  scale: number;
  width: number;
  height: number;
  png: string;
}
interface DebugCall {
  roi: Roi;
  predicted: [number, number] | null;
  fused: FusedCircle | null;
  per_method: {
    method: string;
    candidates: Circle[];
    edges?: { u: number; v: number; inlier: boolean }[];
    mask?: Mask;
  }[];
}
interface PreviewDebug {
  w: number;
  h: number;
  calls: DebugCall[];
  /** Calibrated centre of each calibrated target, raw pixels (docs/08 §8.2). */
  centres?: { target_id: string; u: number; v: number }[];
}

/**
 * Asks the station for the debug data of `view` over its own WebSocket
 * connection (`preview.config`, docs/17 §3.5.3). It returns the newest
 * `preview.debug` data and the newest mask, which comes at most 5 fps.
 */
function usePreviewDebug(view: DebugView, onConfidence?: (confidence: number | null) => void) {
  const confidence = useLatest(onConfidence);
  const [debug, setDebug] = useState<PreviewDebug | null>(null);
  const [mask, setMask] = useState<Mask | null>(null);
  useEffect(() => {
    const report = (value: number | null) => confidence.current?.(value);
    const socket = new WebSocket(stationSocketUrl());
    socket.onopen = () => {
      const clientId = `preview-debug-${Math.random().toString(36).slice(2)}`;
      socket.send(
        JSON.stringify({
          type: 'hello',
          data: { protocol: PROTOCOL, client_id: clientId, want: ['preview'] },
        }),
      );
      socket.send(JSON.stringify({ type: 'preview.config', data: { debug: view } }));
    };
    socket.onmessage = (event: MessageEvent) => {
      if (typeof event.data !== 'string') return;
      const message = JSON.parse(event.data) as { type?: string; data?: PreviewDebug };
      if (message.type !== 'preview.debug' || !message.data) return;
      const data = message.data;
      setDebug(data);
      // A frame without a fused circle keeps the last confidence.
      const fused = data.calls.map((call) => call.fused).filter((circle) => circle !== null);
      const newest = fused[fused.length - 1]?.confidence;
      if (newest !== undefined) confidence.current?.(newest);
      const found = data.calls.flatMap((call) => call.per_method).find((method) => method.mask);
      if (found?.mask) setMask(found.mask);
    };
    return () => {
      // Set the debug mode of this client to `raw` before the close, so
      // the station stops the debug collection at once (FR-COACH-002).
      if (socket.readyState === WebSocket.OPEN)
        socket.send(JSON.stringify({ type: 'preview.config', data: { debug: 'raw' } }));
      socket.close();
      report(null);
    };
  }, [view, confidence]);
  return { debug, mask };
}

/**
 * Draws the debug vectors over the preview image; the image itself is not
 * changed. The calibrated centre crosshair is the one of `targetId`.
 * `onConfidence` gets the confidence of the newest fused circle.
 */
export default function PreviewDebugOverlay({
  view,
  targetId,
  onConfidence,
}: {
  view: DebugView;
  targetId: string;
  onConfidence?: (confidence: number | null) => void;
}) {
  const { debug, mask } = usePreviewDebug(view, onConfidence);
  if (!debug) return null;
  const centre = debug.centres?.find((item) => item.target_id === targetId);
  const show = (...views: DebugView[]) => view === 'all' || views.includes(view);
  const rect = (roi: Roi) => ({ x: roi.x0, y: roi.y0, width: roi.x1 - roi.x0, height: roi.y1 - roi.y0 });
  return (
    <svg
      className="preview-debug-overlay"
      viewBox={`0 0 ${debug.w} ${debug.h}`}
      data-view={view}
      aria-label={t('preview.detectionDebugOverlay')}
      role="img"
    >
      {show('mask') && mask && (
        <image
          className="debug-mask"
          href={`data:image/png;base64,${mask.png}`}
          x={mask.roi.x0}
          y={mask.roi.y0}
          width={mask.width * mask.scale}
          height={mask.height * mask.scale}
          preserveAspectRatio="none"
        />
      )}
      {debug.calls.map((call, index) => (
        <g key={index}>
          {show('roi', 'mask') && <rect className="debug-roi" {...rect(call.roi)} />}
          {show('roi') &&
            call.per_method.flatMap((method) =>
              method.candidates.map((c, i) => (
                <circle key={`${method.method}-${i}`} className="debug-candidate" cx={c.u} cy={c.v} r={c.r} />
              )),
            )}
          {show('roi') && call.predicted && (
            <path
              className="debug-prediction"
              d={`M${call.predicted[0] - 6} ${call.predicted[1]}h12M${call.predicted[0]} ${call.predicted[1] - 6}v12`}
            />
          )}
          {show('edges+fit') &&
            call.per_method.flatMap((method) =>
              (method.edges ?? []).map((edge, i) => (
                <circle
                  key={`${method.method}-e${i}`}
                  className={edge.inlier ? 'debug-edge-inlier' : 'debug-edge-outlier'}
                  cx={edge.u}
                  cy={edge.v}
                  r={1.5}
                />
              )),
            )}
          {show('roi', 'edges+fit') && call.fused && (
            <circle className="debug-fit" cx={call.fused.u} cy={call.fused.v} r={call.fused.r} />
          )}
        </g>
      ))}
      {centre && (
        <path
          className="debug-centre"
          data-u={centre.u}
          data-v={centre.v}
          d={`M${centre.u - 12} ${centre.v}h24M${centre.u} ${centre.v - 12}v24`}
        />
      )}
    </svg>
  );
}
