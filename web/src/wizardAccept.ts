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

/** The steps that a trigger can accept (FR-CAL-017, `Wizard::trigger`). */
export function usesTrigger(view: WizardView): boolean {
  return (
    view.current === 'orientation' ||
    view.current === 'image_quality' ||
    view.current === 'scale_lock' ||
    view.current === 'roll'
  );
}

/**
 * False at the scale lock of a camera that has no scale for the target yet,
 * as on a new station: the later steps need the scale (FR-CAL-007). One step
 * alone has no later steps.
 */
export function canSkip(view: WizardView): boolean {
  return view.single || !view.scale_missing || view.current !== 'scale_lock';
}

/**
 * True when the chained wizard is past the scale lock, but not at its end
 * (FR-CAL-007): the camera has a stored scale, so the station can already
 * measure shots, and the next steps are optional.
 */
export function stationReady(view: WizardView, stored: boolean): boolean {
  const scale = view.steps.find(({ step }) => step === 'scale_lock');
  return (
    stored && !view.single && !view.finished && (scale?.status === 'passed' || scale?.status === 'skipped')
  );
}
