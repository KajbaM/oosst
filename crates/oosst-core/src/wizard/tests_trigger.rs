//! Tests of the trigger as the accept action (FR-CAL-017).

use super::{TriggerOutcome, Wizard, WizardSample, WizardStep, TRIGGER_PAUSE_US};
use crate::geometry::CalibrationParams;

const BLACK_MM: f64 = 59.5;
/// 100 fps.
const PERIOD_US: i64 = 10_000;

fn single(step: WizardStep) -> Wizard {
    Wizard::single(step, CalibrationParams::default(), 640, 480, BLACK_MM)
}

/// Feeds the target from `from_us` to `to_us` with one radius.
fn feed(wizard: &mut Wizard, from_us: i64, to_us: i64, r_px: f64) {
    let mut t_us = from_us;
    while t_us < to_us {
        wizard.feed(WizardSample {
            t_us,
            raw_u_px: 320.0,
            raw_v_px: 240.0,
            r_px,
        });
        t_us += PERIOD_US;
    }
}

fn locked_radius(wizard: &Wizard) -> f64 {
    wizard.view().scale_lock.expect("result").report.median_r_px
}

#[test]
fn fr_cal_017_scale_lock_measures_the_samples_before_the_trigger() {
    let mut wizard = single(WizardStep::ScaleLock);
    // The user is near the target at first, and the step has a result.
    feed(&mut wizard, 0, 2_000_000, 80.0);
    assert_eq!(locked_radius(&wizard), 80.0);
    // Then the user stands at the firing line and holds the gun.
    feed(&mut wizard, 2_000_000, 5_000_000, 50.0);
    assert_eq!(locked_radius(&wizard), 80.0, "the first result stays");
    let trigger = wizard.trigger(5_000_000, true);
    assert_eq!(trigger, Some(TriggerOutcome::Accept));
    assert_eq!(locked_radius(&wizard), 50.0);
    wizard.accept().expect("accept");
    assert!((wizard.params().scale.s_locked.expect("scale") - 50.0 / 29.75).abs() < 1e-9);
}

#[test]
fn fr_cal_017_scale_lock_does_not_use_samples_after_the_trigger() {
    let mut wizard = single(WizardStep::ScaleLock);
    feed(&mut wizard, 0, 2_000_000, 50.0);
    // The frames of the follow-through can arrive before the sound.
    feed(&mut wizard, 2_000_000, 2_200_000, 70.0);
    assert_eq!(
        wizard.trigger(1_995_000, true),
        Some(TriggerOutcome::Accept)
    );
    assert_eq!(locked_radius(&wizard), 50.0);
}

#[test]
fn fr_cal_017_a_trigger_without_the_target_accepts_nothing() {
    let mut wizard = single(WizardStep::ScaleLock);
    assert_eq!(
        wizard.trigger(100_000, true),
        Some(TriggerOutcome::NoTarget)
    );
    feed(&mut wizard, 0, 2_000_000, 50.0);
    // The gun is down for 1 s: the earlier result stays, not accepted.
    assert_eq!(
        wizard.trigger(3_000_000, true),
        Some(TriggerOutcome::NoTarget)
    );
    // In view again, but too short for the scale lock.
    feed(&mut wizard, 3_000_000, 3_700_000, 60.0);
    assert_eq!(
        wizard.trigger(3_700_000, true),
        Some(TriggerOutcome::NoTarget)
    );
    assert_eq!(locked_radius(&wizard), 50.0);
    assert_eq!(wizard.current_step(), Some(WizardStep::ScaleLock));
}

#[test]
fn fr_cal_017_a_result_with_advice_is_not_accepted() {
    let mut wizard = single(WizardStep::ScaleLock);
    // The user walks: the radius changes by much more than 2 %.
    let radii = [40.0, 45.0, 50.0, 55.0, 60.0];
    for (index, radius) in radii.into_iter().enumerate() {
        let from_us = index as i64 * 300_000;
        feed(&mut wizard, from_us, from_us + 300_000, radius);
    }
    assert_eq!(
        wizard.trigger(1_500_000, true),
        Some(TriggerOutcome::NotGood)
    );

    let mut wizard = single(WizardStep::ImageQuality);
    feed(&mut wizard, 0, 1_000_000, 50.0);
    assert_eq!(
        wizard.trigger(1_000_000, false),
        Some(TriggerOutcome::NotGood)
    );
    assert_eq!(
        wizard.trigger(1_000_000, true),
        Some(TriggerOutcome::Accept)
    );
}

#[test]
fn fr_cal_017_the_noise_after_a_trigger_does_not_accept_the_next_step() {
    let mut wizard = Wizard::chain(CalibrationParams::default(), 640, 480, BLACK_MM);
    while wizard.current_step() != Some(WizardStep::ImageQuality) {
        wizard.skip().expect("skip");
    }
    let end_us = 10_000_000;
    feed(&mut wizard, 0, end_us, 50.0);
    assert_eq!(wizard.trigger(end_us, true), Some(TriggerOutcome::Accept));
    wizard.accept().expect("accept");
    assert_eq!(wizard.current_step(), Some(WizardStep::ScaleLock));
    feed(&mut wizard, end_us, end_us + 2_000_000, 50.0);
    let next_us = end_us + TRIGGER_PAUSE_US;
    assert_eq!(
        wizard.trigger(next_us - 1, true),
        Some(TriggerOutcome::Repeated)
    );
    assert_eq!(wizard.trigger(next_us, true), Some(TriggerOutcome::Accept));
}

/// The roll step gives way to the tap test, and a single step ends the
/// wizard: the noise is then no tap and no shot.
#[test]
fn fr_cal_017_the_pause_after_a_trigger_continues_after_the_last_step() {
    let mut wizard = single(WizardStep::ScaleLock);
    feed(&mut wizard, 0, 3_000_000, 50.0);
    assert!(!wizard.trigger_pause(3_000_000));
    assert_eq!(
        wizard.trigger(3_000_000, true),
        Some(TriggerOutcome::Accept)
    );
    wizard.accept().expect("accept");
    assert_eq!(wizard.current_step(), None);
    let next_us = 3_000_000 + TRIGGER_PAUSE_US;
    assert!(wizard.trigger_pause(next_us - 1));
    assert_eq!(
        wizard.trigger(next_us - 1, true),
        Some(TriggerOutcome::Repeated)
    );
    assert!(!wizard.trigger_pause(next_us));
    assert_eq!(wizard.trigger(next_us, true), None);
}

#[test]
fn fr_cal_017_steps_without_a_hold_do_not_use_the_trigger() {
    for step in [
        WizardStep::DeviceCheck,
        WizardStep::TapTest,
        WizardStep::Zeroing,
        WizardStep::TeachShots,
    ] {
        assert_eq!(single(step).trigger(1_000_000, true), None, "{step:?}");
    }
    // The orientation and the roll need their movements first.
    for step in [WizardStep::Orientation, WizardStep::Roll] {
        let mut wizard = single(step);
        feed(&mut wizard, 0, 1_000_000, 50.0);
        assert_eq!(
            wizard.trigger(1_000_000, true),
            Some(TriggerOutcome::NoResult)
        );
    }
}
