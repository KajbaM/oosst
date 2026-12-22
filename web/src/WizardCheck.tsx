import { AlertTriangle, CheckCircle2, CircleDashed, XCircle } from 'lucide-react';
import { t, type MessageKey } from './i18n';

const STATES = {
  pass: { icon: CheckCircle2, className: 'wizard-pass', text: 'wizard.pass' },
  fail: { icon: XCircle, className: 'wizard-fail', text: 'wizard.fail' },
  advice: { icon: AlertTriangle, className: 'wizard-fail', text: 'wizard.advice' },
  unknown: { icon: CircleDashed, className: 'wizard-unknown', text: 'wizard.unknown' },
} as const satisfies Record<string, { icon: unknown; className: string; text: MessageKey }>;

/**
 * One pass/fail indicator of a wizard step (docs/13 §7.5). `null` is a value
 * that the station has not measured. An `advisory` check does not decide the
 * step.
 */
export default function WizardCheck({
  ok,
  label,
  advisory = false,
}: {
  ok: boolean | null;
  label: string;
  advisory?: boolean;
}) {
  const state = STATES[ok === null ? 'unknown' : ok ? 'pass' : advisory ? 'advice' : 'fail'];
  const Icon = state.icon;
  return (
    <li className={`wizard-check ${state.className}`}>
      <Icon size={14} aria-hidden="true" />
      <span>{label}</span>
      <strong>{t(state.text)}</strong>
    </li>
  );
}
