## Context

The camera path gives samples only with a calibration: `live_aims_since` returned nothing without one. The wizard measures from raw pixels, so it does not need the calibration before the scale lock.

## Decisions

- **Raw samples without an aim point.** The alternative was a calibration with a guessed scale. Then the session would have wrong aim points, and rule A10 does not allow this. A sample without a scale is a rejected sample for the session, with its raw detection in the library (A9).
- **The scale lock is necessary, the other steps are not.** A session without a scale has no use after the wizard: no aim, no score, no zeroing.
- **The frame size comes with the samples.** The wizard starts before the camera gives its first frame. A wait for the camera in the start request can need some seconds.
- **A wizard that ends without a scale discards its session.** The session has no shots, and the user can undo the discard.
