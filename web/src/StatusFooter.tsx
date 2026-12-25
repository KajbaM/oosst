import { footerItems, type StationPerf, type StationStatus } from './stationStatus';
import { useTracePoints } from './liveView';
import type { StreamStatus } from './stream';
import type { Snapshot } from './types';
import './StatusFooter.css';
import { t } from './i18n';
import { useNow } from './useNow';

interface Props {
  connected: boolean;
  streamStatus: StreamStatus | null;
  snapshot: Snapshot;
  status: StationStatus;
  /** Tracking quality of the live trace (simulator sessions), percent. */
  traceTrackingPct: number | null;
  /** The newest station `perf` message (FR-NET-005). */
  perf?: StationPerf | null;
}

/** The sample count of the live trace. It changes with each frame. */
function TracePoints() {
  return <strong>{useTracePoints()}</strong>;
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
  perf = null,
}: Props) {
  const now = useNow();
  const items = footerItems({
    samples: status.samples,
    settings: status.settings,
    thresholds: status.thresholds,
    snapshot,
    connected,
    traceTrackingPct,
    now_ms: now,
    perf,
  });
  const level = status.doc?.audio.level_dbfs;
  const meter =
    typeof level === 'number' && status.doc?.audio.running ? Math.max(0, Math.min(1, (level + 60) / 60)) : 0;
  return (
    <footer className="status-footer" aria-label={t('status.stationStatus')}>
      <span>
        <i className={`footer-indicator ${connected ? 'active' : ''}`} />{' '}
        {connected
          ? t('status.streaming')
          : streamStatus?.state === 'reconnecting'
            ? t('status.reconnecting')
            : t('status.disconnected')}
      </span>
      {connected && streamStatus?.e2eP50Ms != null && (
        <span
          className={`footer-item level-${
            (streamStatus.e2eP95Ms ?? streamStatus.e2eP50Ms) > status.thresholds.latency_warn_ms
              ? 'warn'
              : 'ok'
          }`}
          data-footer="latency"
          title={t('status.liveLatencySampleTime')}
        >
          {t('status.latency')}{' '}
          <strong>
            {t('status.latencyValue', {
              p50: Math.round(streamStatus.e2eP50Ms),
              p95: Math.round(streamStatus.e2eP95Ms ?? streamStatus.e2eP50Ms),
            })}
          </strong>
        </span>
      )}
      <span>
        {t('status.traceSamples')} <TracePoints />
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
        {/* Without a session, `input_mode` has the start value and no input runs. */}
        {snapshot.session_id !== null &&
          (snapshot.input_mode === 'camera' ? t('status.cameraLiveAim') : t('status.simulatedAimTrace30'))}
      </span>
    </footer>
  );
}
