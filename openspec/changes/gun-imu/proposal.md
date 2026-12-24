## Why
The camera shows where the gun points at 60 to 250 frames a second. It does not show the fast movement between two frames, the cant of the gun around the bore axis, or the movement after the target leaves the frame. An inertial measurement unit (IMU: accelerometer and gyroscope) on the gun gives these values at 1000 Hz.

Uses for the shooter:
- the tremor of the hand from 8 to 12 Hz. A [study with 17 air pistol shooters](https://pubmed.ncbi.nlm.nih.gov/38676055/) found weak relations between the tremor and the score in the elite group only.
- the movement of the gun at the release (a jerk of the trigger finger)
- the cant, and its repeatability from shot to shot

## What Changes
- FR-SEN-020: an IMU source at 200 to 1000 Hz, with range, scale and saturation.
- FR-SEN-021: the axes of the IMU are aligned to the gun with the camera, without a measurement by the user.
- FR-SEN-022: the time of the IMU is aligned to the camera and the microphone.
- FR-SEN-023: metrics for tremor, sway velocity, release movement and cant.

## Out of scope
- The IMU does not detect, confirm or reject a shot. Q-SEN-6 asks the owner about this later step. It could reject shots of the neighbour lanes, because only the own gun moves.
- An aim point from the IMU. A gyroscope drifts, and the camera already gives the aim.
- A sensor on the body of the shooter.
- A finished board. The proposal gives candidate parts; the owner decides (Q-SEN-4).

## Impact
Depends on `sensor-streams`. Capability: `sensors`. Code: `oosst-core` (`sensor::imu`, analyzers), `oosst-station` (wizard), `web/`. Milestone: M13.
