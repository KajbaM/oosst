import { useCallback, useEffect, useRef, useState } from 'react';
import { errorMessage, requestJson } from './api';
import type { WizardState } from './CalibrationWizard';
import { showInView } from './showInView';
import { t } from './i18n';
import { useDialogFocus } from './keyboard';
import type { Snapshot, TargetSwapView } from './types';

const WIZARD = '/api/v1/calibration/wizard';
/** Poll period of the wizard state while the scale re-lock runs. */
const POLL_MS = 400;

interface Props {
  swap: TargetSwapView;
  snapshot: Snapshot;
  targetName: string;
  /** The role can start the calibration wizard (owner). */
  canRelock: boolean;
  /** Absent when the role cannot run the command (FR-NET-003). */
  onConfirm?: () => void;
  onSkip?: () => void;
}

/**
 * The swap dialog of a target-swap break (FR-MOD-008, docs/12 §3.4). In a
 * camera session it offers the wizard step `scale_lock` for the new
 * target, also when the camera has no scale for it yet. Confirm needs a scale for the new target. Skip always continues;
 * without a scale the station writes a counted warning.
 */
export default function TargetSwapDialog({
  swap,
  snapshot,
  targetName,
  canRelock,
  onConfirm,
  onSkip,
}: Props) {
  const camera = snapshot.input_mode === 'camera';
  const [wizard, setWizard] = useState<WizardState | null>(null);
  const [notice, setNotice] = useState('');
  const [error, setError] = useState('');
  const [pollError, setPollError] = useState('');

  // The poll has its own error, so it does not remove the error of a command.
  const send = useCallback(async (path: string, method = 'GET', body?: object) => {
    const report = method === 'GET' ? setPollError : setError;
    report('');
    try {
      const next = await requestJson<WizardState>(path, {
        method,
        body: body ? JSON.stringify(body) : undefined,
      });
      setWizard(next);
      return next;
    } catch (reason) {
      report(t('swap.error', { message: errorMessage(reason) }));
      return null;
    }
  }, []);

  // A re-lock can run already, for example after a reload.
  const relockAllowed = camera && canRelock;
  useEffect(() => {
    if (relockAllowed) void send(WIZARD);
  }, [relockAllowed, send]);
  const running = Boolean(wizard?.active && wizard.target_id === swap.to);
  useEffect(() => {
    if (!running) return;
    const timer = window.setInterval(() => void send(WIZARD), POLL_MS);
    return () => window.clearInterval(timer);
  }, [running, send]);

  async function accept() {
    const accepted = await send(`${WIZARD}/accept`, 'POST');
    if (!accepted) return;
    const scale = accepted.wizard?.scale_lock?.s_locked;
    const stored = accepted.version
      ? t('wizard.stored', { reason: accepted.version.reason })
      : t('wizard.notStored', { message: accepted.storage?.message ?? '' });
    setNotice(`${t('swap.relocked', { scale: scale?.toFixed(3) ?? '—' })} ${stored}`);
    // The step is complete: stop the wizard. The break stays.
    await send(WIZARD, 'DELETE');
  }

  const result = running ? wizard?.wizard?.scale_lock : null;
  const dialog = useRef<HTMLElement | null>(null);
  // NFR-USA-003: the dialog takes and keeps the focus. It has no Escape:
  // the session waits for the shooter to confirm the new target or to skip.
  useDialogFocus(dialog);
  return (
    <div className="dialog-backdrop" role="presentation">
      <section
        ref={dialog}
        className="session-dialog target-swap-dialog"
        role="dialog"
        aria-label={t('swap.title')}
      >
        <div className="dialog-heading">
          <h2>{t('swap.title')}</h2>
        </div>
        <p>{t('swap.instruction', { target: targetName })}</p>
        {!camera && <p className="dialog-hint">{t('swap.simulator')}</p>}
        {camera && !swap.scale && (
          <div className="settings-warning" role="alert">
            {t('swap.noScale')}
          </div>
        )}
        {relockAllowed && (
          <div className="target-swap-relock" role="group" aria-label={t('swap.relock')}>
            {swap.scale && <p className="dialog-hint">{t('swap.relockHint')}</p>}
            {running ? (
              result ? (
                <>
                  <p>
                    {t('wizard.scale.locked', {
                      scale: result.s_locked.toFixed(3),
                      rref: result.r_ref_mm.toFixed(2),
                    })}
                  </p>
                  <button type="button" className="button button-primary" onClick={() => void accept()}>
                    {t('wizard.accept')}
                  </button>
                </>
              ) : (
                <>
                  <p>{t('wizard.scale.instruction')}</p>
                  <p>{t('wizard.waiting', { samples: wizard?.wizard?.samples_used ?? 0 })}</p>
                </>
              )
            ) : (
              <button
                type="button"
                className="button button-secondary"
                onClick={() => {
                  setNotice('');
                  void send(WIZARD, 'POST', { target_id: swap.to, step: 'scale_lock' });
                }}
              >
                {t(swap.scale ? 'swap.relock' : 'swap.lock')}
              </button>
            )}
            {notice && <p role="status">{notice}</p>}
          </div>
        )}
        {(error || pollError) && (
          <p className="dialog-error" role="alert" ref={error ? showInView : undefined}>
            {error || pollError}
          </p>
        )}
        <div className="dialog-actions">
          {onSkip && (
            <button
              type="button"
              className="button button-secondary"
              disabled={!snapshot.actions?.skip}
              onClick={onSkip}
            >
              {t('swap.skip')}
            </button>
          )}
          {onConfirm && (
            <button
              type="button"
              className="button button-primary"
              disabled={!snapshot.actions?.target_confirm}
              onClick={onConfirm}
            >
              {t('swap.confirm')}
            </button>
          )}
        </div>
      </section>
    </div>
  );
}
