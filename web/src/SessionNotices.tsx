import type { MetricCollection } from './analysisPreferences';
import { t } from './i18n';
import { DiscardToast, SessionSummaryDialog } from './SessionRuntime';
import TargetSwapDialog from './TargetSwapDialog';
import type { Shot, Snapshot } from './types';
import type { TargetName } from './useNewSession';

/**
 * The messages of the session state in the Live view and the Coach view:
 * the undo of a discard, the target swap and the summary at the end.
 */
export default function SessionNotices({
  snapshot,
  targets,
  shots,
  metrics,
  can,
  onCommand,
  summaryOpen,
  onCloseSummary,
}: {
  snapshot: Snapshot;
  targets: TargetName[];
  /** The shots of the statistics (no deleted or excluded shots). */
  shots: Shot[];
  metrics: MetricCollection | null;
  can: (name: string) => boolean;
  onCommand: (name: string, args?: Record<string, unknown>) => void;
  summaryOpen: boolean;
  onCloseSummary: () => void;
}) {
  return (
    <>
      {snapshot.status === 'discarded' && (
        <DiscardToast
          snapshot={snapshot}
          onUndo={can('session.discard.undo') ? () => onCommand('session.discard.undo') : undefined}
        />
      )}
      {snapshot.target_swap && ['running', 'paused'].includes(snapshot.status) && (
        <TargetSwapDialog
          key={`${snapshot.session_id ?? ''}|${snapshot.target_swap.to}`}
          swap={snapshot.target_swap}
          snapshot={snapshot}
          targetName={
            targets.find((item) => item.id === snapshot.target_swap?.to)?.name ?? snapshot.target_swap.to
          }
          canRelock={can('calib.wizard.start')}
          onConfirm={can('target.confirm') ? () => onCommand('target.confirm') : undefined}
          onSkip={can('timer.skip') ? () => onCommand('timer.skip') : undefined}
        />
      )}
      {summaryOpen && snapshot.status === 'ended' && (
        <SessionSummaryDialog
          snapshot={snapshot}
          targets={targets}
          shots={shots}
          metrics={metrics}
          onClose={onCloseSummary}
          onDiscard={
            can('session.discard')
              ? () => {
                  if (window.confirm(t('app.deleteSessionPermanentlyYou'))) {
                    onCloseSummary();
                    onCommand('session.discard', { confirm: true });
                  }
                }
              : undefined
          }
        />
      )}
    </>
  );
}
