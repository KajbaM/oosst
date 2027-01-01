import { formatBytes } from './diagnostics';
import { readinessLine, sessionRuns, topBarIndicator } from './readiness';
import { useReadiness } from './readinessPoll';
import { missingForCamera } from './SessionInputSource';
import { useGuideHidden } from './StartGuide';
import type { Snapshot } from './types';

/** What the page shows before a session: the readiness, the start guide and the banner line. */
export function useStartState({
  snapshot,
  rememberedTarget,
  live,
  mayStart,
}: {
  snapshot: Snapshot;
  /** The target of the last session of this browser. */
  rememberedTarget: string | undefined;
  /** The Live view shows. */
  live: boolean;
  /** The role can calibrate and start a session. */
  mayStart: boolean;
}) {
  // FR-PRO-003: the readiness of the target of the last session, when no session runs.
  const noSession = !sessionRuns(snapshot);
  // After a start of the station there is no last session: the last session
  // of this browser gives the target (FR-SES-012).
  const targetInUse = snapshot.session_id ? snapshot.target_id : (rememberedTarget ?? snapshot.target_id);
  const readiness = useReadiness(noSession && targetInUse ? targetInUse : null);
  const readinessIndicator = topBarIndicator({
    sessionRuns: !noSession,
    inputMode: snapshot.input_mode,
    readiness: readiness.readiness,
    error: Boolean(readiness.error),
  });
  // FR-UI-010: before the first session, a station without a complete camera
  // setup shows the start guide. It tells the next step, so there is no line.
  // A station with simulated devices is ready, and its guide offers the demo.
  const [guideHidden] = useGuideHidden();
  const missing = readiness.readiness ? missingForCamera(readiness.readiness).length : 0;
  const guide =
    !guideHidden &&
    !snapshot.session_id &&
    mayStart &&
    readiness.readiness !== null &&
    (missing > 0 || readiness.readiness.calibration.simulated)
      ? readiness.readiness
      : null;
  // FR-PRO-003: a failed item gives one Live banner line with one "Open settings".
  const line =
    live && (!guide || missing === 0) && readiness.readiness
      ? readinessLine(readiness.readiness, formatBytes)
      : null;

  return { noSession, targetInUse, readiness, readinessIndicator, guide, line };
}
