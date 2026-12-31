import { useEffect } from 'react';
import { t } from './i18n';
import type { RejectedTrigger } from './liveStation';
import { useNotify } from './Notifications';

/** Rejected triggers and station errors are toasts (FR-UI-004, A10). */
export function useLiveNotices({
  trigger,
  error,
  faceError,
}: {
  /** The latest rejected audio trigger. */
  trigger: RejectedTrigger | null;
  /** The error of the last command, else an empty text. */
  error: string;
  /** The error of the load of the target face, else null. */
  faceError: string | null;
}) {
  const notify = useNotify();
  useEffect(() => {
    if (!trigger) return;
    notify({
      tone: 'warn',
      label: t('app.rejectedShotTrigger'),
      key: 'trigger',
      timeoutMs: 6000,
      text:
        typeof trigger.level === 'number'
          ? t('app.shotTriggerRejectedLevel', {
              level: trigger.level.toFixed(1),
              reason: trigger.reason,
            })
          : t('app.shotTriggerRejected', { reason: trigger.reason }),
    });
  }, [trigger, notify]);
  useEffect(() => {
    if (error) notify({ tone: 'error', label: t('app.stationMessage'), key: 'station-error', text: error });
  }, [error, notify]);
  useEffect(() => {
    if (faceError !== null)
      notify({
        tone: 'error',
        label: t('app.stationMessage'),
        key: 'target-face',
        text: t('app.targetNotLoaded', { message: faceError }),
      });
  }, [faceError, notify]);
}
