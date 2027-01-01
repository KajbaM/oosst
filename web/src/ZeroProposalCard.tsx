import { useState } from 'react';
import { Crosshair } from 'lucide-react';
import { fixed } from './decimalText';
import { t, type MessageKey } from './i18n';
import { useNotify } from './Notifications';
import type { ZeroProposal } from './types';
import { textCodec, useViewSetting } from './viewSettings';
import './StartGuide.css';

interface Props {
  sessionId: string;
  proposal: ZeroProposal;
  /** Sends one command to the session actor (docs/17 §3.9). */
  onCommand: (name: string, args: Record<string, unknown>) => Promise<unknown>;
}

/**
 * The place of the group, as the shooter sees it: the zero change moves the
 * group to the centre, so the group is on the other side.
 */
export function groupPlace({ dx_mm, dy_mm }: ZeroProposal): string | null {
  const part = (value: number, plus: MessageKey, minus: MessageKey) => {
    const mm = Math.abs(value).toFixed(1);
    return Number(mm) === 0 ? [] : [t(value < 0 ? plus : minus, { mm })];
  };
  const parts = [
    ...part(dx_mm, 'zeroProposal.right', 'zeroProposal.left'),
    ...part(dy_mm, 'zeroProposal.high', 'zeroProposal.low'),
  ];
  if (!parts.length) return null;
  return parts.length === 1 ? parts[0] : t('zeroProposal.both', { x: parts[0], y: parts[1] });
}

/**
 * The offer to move the zero after the calibration shots of a quick zero
 * (FR-CAL-018). The station calculates the change. "Keep the zero" closes
 * the card in this browser.
 */
export default function ZeroProposalCard({ sessionId, proposal, onCommand }: Props) {
  const notify = useNotify();
  const [kept, setKept] = useViewSetting('live', 'zero_kept', textCodec, '');
  const [busy, setBusy] = useState(false);
  const offer = `${sessionId} ${proposal.shot_ids.join(',')}`;
  if (kept === offer) return null;
  const place = groupPlace(proposal);

  async function move() {
    setBusy(true);
    try {
      const reply = (await onCommand('calib.mpi_zero', {
        shot_ids: proposal.shot_ids,
        scope: 'from_now',
      })) as { correction: { zero_x_mm: number; zero_y_mm: number } };
      notify({
        tone: 'success',
        label: t('nudge.zeroChanged'),
        key: 'zero',
        text: t('nudge.zeroNowMm', {
          zero_x_mm: fixed(reply.correction.zero_x_mm, 2),
          zero_y_mm: fixed(reply.correction.zero_y_mm, 2),
        }),
      });
    } catch (reason) {
      notify({
        tone: 'error',
        label: t('nudge.zeroChangeFailed'),
        text: reason instanceof Error ? reason.message : t('nudge.zeroChangeFailed'),
      });
    } finally {
      setBusy(false);
    }
  }

  const shots = proposal.shot_ids.length;
  return (
    <section className="start-guide zero-proposal" aria-label={t('zeroProposal.title')}>
      <div className="start-guide-choice">
        <h2>{t('zeroProposal.title')}</h2>
        <p role="status">
          {place ? t('zeroProposal.text', { shots, place }) : t('zeroProposal.centred', { shots })}
        </p>
        {proposal.large && <p className="start-guide-error form-error">{t('coach.calibration.large')}</p>}
        <div className="zero-proposal-actions">
          {place && (
            <button
              type="button"
              className="button button-primary"
              disabled={busy}
              onClick={() => void move()}
            >
              <Crosshair size={15} aria-hidden="true" /> {t('zeroProposal.move')}
            </button>
          )}
          <button
            type="button"
            className="button button-secondary"
            disabled={busy}
            onClick={() => setKept(offer)}
          >
            {t(place ? 'zeroProposal.keep' : 'zeroProposal.close')}
          </button>
        </div>
      </div>
    </section>
  );
}
