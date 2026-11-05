import { footerItems, type StationStatus } from './stationStatus';
import type { Snapshot } from './types';
import './StatusFooter.css';

interface Props {
  connected: boolean;
  snapshot: Snapshot;
  status: StationStatus;
  /** Tracking quality of the live trace (simulator sessions), percent. */
  traceTrackingPct: number | null;
  tracePoints: number;
}

/**
 * Footer on every view (FR-UI-001, docs/13 §2): capture/processing rate,
 * drops over 60 s, tracking quality (FR-TRK-005), vision latency,
 * calibration, microphone, storage and clients. Each item turns amber or
 * red past its `ui.footer.*` threshold.
 */
export default function StatusFooter({ connected, snapshot, status, traceTrackingPct, tracePoints }: Props) {
  const items = footerItems({
    samples: status.samples,
    settings: status.settings,
    thresholds: status.thresholds,
    snapshot,
    connected,
    traceTrackingPct,
    now_ms: Date.now(),
  });
  const level = status.doc?.audio.level_dbfs;
  const meter =
    typeof level === 'number' && status.doc?.audio.running ? Math.max(0, Math.min(1, (level + 60) / 60)) : 0;
  return (
    <footer className="status-footer" aria-label="Station status">
      <span>
        <i className={`footer-indicator ${connected ? 'active' : ''}`} />{' '}
        {connected ? 'STREAMING' : 'DISCONNECTED'}
      </span>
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
