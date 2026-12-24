import type { WizardView } from './CalibrationWizard';

/**
 * True when the station can accept the active step (FR-CAL-007): the step
 * has a result, and the result is good. The station refuses the other steps
 * (`oosst_core::wizard`).
 */
export function canAccept(view: WizardView): boolean {
  switch (view.current) {
    // The image-quality step only advises: accept passes it (FR-CAL-003).
    case 'image_quality':
      return true;
    case 'device_check':
      return Boolean(view.device_check?.passed);
    case 'teach_shots':
      return view.taught?.live != null || view.taught?.dry != null;
    case 'orientation':
      // A movement that is not clear gives a result without a proposal.
      return view.orientation?.proposal != null;
    case 'scale_lock':
      return view.scale_lock !== null;
    case 'roll':
      return view.roll?.vertical_ok === true;
    case 'tap_test':
      return view.tap_test?.result?.accepted === true;
    case 'zeroing':
      return Boolean(view.zeroing?.result);
    default:
      return false;
  }
}
