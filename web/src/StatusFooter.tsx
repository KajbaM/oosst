import { footerItems, type StationPerf, type StationStatus } from './stationStatus';
import type { StreamStatus } from './stream';
import type { Snapshot } from './types';
import './StatusFooter.css';

interface Props {
  connected: boolean;
  streamStatus: StreamStatus | null;
  snapshot: Snapshot;
  status: StationStatus;
  /** Tracking quality of the live trace (simulator sessions), percent. */
  traceTrackingPct: number | null;
  tracePoints: number;
  /** The newest station `perf` message (FR-NET-005). */
  perf?: StationPerf | null;
}

/**
 * Footer on every view (FR-UI-001, docs/13 §2): capture/processing rate,
 * drops over 60 s, tracking quality (FR-TRK-005), pipeline latency, CPU,
 * calibration, microphone, storage and clients. The station `perf` channel
 * (FR-NET-005) gives the rates, drops, tracking, latency and CPU. Each item
 * turns amber or red past its `ui.footer.*` threshold.
 */
export default function StatusFooter({
  connected,
  streamStatus,
  snapshot,
  status,
  traceTrackingPct,
  tracePoints,
  perf = null,
}: Props) {
  const items = footerItems({
    samples: status.samples,
    settings: status.settings,
    thresholds: status.thresholds,
    snapshot,
    connected,
    traceTrackingPct,
    now_ms: Date.now(),
    perf,
  });
  const level = status.doc?.audio.level_dbfs;
  const meter =
    typeof level === 'number' && status.doc?.audio.running ? Math.max(0, Math.min(1, (level + 60) / 60)) : 0;
  return (
    <footer className="status-footer" aria-label="Station status">
      <span>
        <i className={`footer-indicator ${connected ? 'active' : ''}`} />{' '}
        {connected ? 'STREAMING' : streamStatus?.state === 'reconnecting' ? 'RECONNECTING' : 'DISCONNECTED'}
      </span>
      {connected && streamStatus?.e2eP50Ms != null && (
        <span
          className={`footer-item level-${
            (streamStatus.e2eP95Ms ?? streamStatus.e2eP50Ms) > status.thresholds.latency_warn_ms
              ? 'warn'
              : 'ok'
          }`}
          data-footer="latency"
          title="Live latency from sample time to this screen (p50 / p95), docs/17 §3.8"
        >
          LATENCY{' '}
          <strong>
            {Math.round(streamStatus.e2eP50Ms)} / {Math.round(streamStatus.e2eP95Ms ?? streamStatus.e2eP50Ms)}{' '}
            ms
          </strong>
        </span>
      )}
      <span>
        TRACE SAMPLES <strong>{tracePoints}</strong>
      </span>
      {items.map((item) => (
        <span
          key={item.key}
          className={`footer-item level-${item.level}`}
          data-footer={item.key}
          data-level={item.level}
          title={item.title}
        >
          {item.label} <strong>{item.value}</strong>
          {item.key === 'mic' && (
            <i className="footer-meter" aria-hidden="true">
              <b style={{ width: `${(meter * 100).toFixed(0)}%` }} />
            </i>
          )}
        </span>
      ))}
      <span className="footer-right">
        {snapshot.input_mode === 'camera' ? 'CAMERA · LIVE AIM' : 'SIMULATED AIM TRACE · 30 FPS'}
      </span>
    </footer>
  );
}
