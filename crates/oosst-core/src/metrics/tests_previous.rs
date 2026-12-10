//! The previous shot of `interval_s` (FR-MET-002, docs/11 §2, Q-MET-5).

use super::previous_shot_us;

#[test]
fn fr_met_002_previous_shot_is_the_latest_counted_shot() {
    // (time, counts in the results): shot 2 is deleted, shot 4 excluded.
    let shots = [
        (1_000_000, true),
        (2_000_000, false),
        (3_000_000, true),
        (4_000_000, false),
        (5_000_000, true),
    ];
    assert_eq!(previous_shot_us(shots, 5_000_000), Some(3_000_000));
    assert_eq!(previous_shot_us(shots, 3_000_000), Some(1_000_000));
    // The order of the shots does not matter (a promoted late shot).
    let mut reversed = shots;
    reversed.reverse();
    assert_eq!(previous_shot_us(reversed, 5_000_000), Some(3_000_000));
    // A shot at the same time is not before the shot.
    assert_eq!(previous_shot_us(shots, 1_000_000), None);
    assert_eq!(previous_shot_us([], 1_000_000), None);
    assert_eq!(previous_shot_us([(1_000_000, false)], 2_000_000), None);
}
