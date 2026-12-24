## ADDED Requirements

### Requirement: FR-SEN-020 IMU on the gun
The station SHALL take acceleration and angular rate from an IMU at a rate from 200 to 1000 Hz with the range and the scale that the device gives. A sample at the end of the range SHALL count as saturated. The station SHALL show the measured rate and SHALL warn when it differs from the nominal rate by more than 2 %.

Priority: S (Should) · Milestone: M13 · Ref: 18 §4 · Origin: project owner request, 2026-12-24

#### Scenario: Scale
- **WHEN** a device with `acc_lsb_per_g` 2048 sends the acceleration 1024, 0, 2048
- **THEN** the values are 0.5 g, 0 g and 1.0 g, and the stored sample has the raw counts

#### Scenario: Saturated sample
- **WHEN** one of 1000 samples has the value 32767 on one axis
- **THEN** the saturation counter of the stream is 1

#### Scenario: Wrong rate
- **WHEN** a device with a nominal rate of 1000 Hz sends 950 samples each second
- **THEN** the device card shows "950 Hz of 1000 Hz" as a warning

### Requirement: FR-SEN-021 Axes of the IMU from the calibration sweeps
The calibration wizard SHALL calculate the rotation from the IMU axes to the gun axes from the aim velocity and the angular rate of the horizontal and vertical sweeps and from gravity. It SHALL show the residual and SHALL refuse a result with a residual above 20 %. The raw samples SHALL NOT change.

Priority: S (Should) · Milestone: M13 · Ref: 18 §3, 10 §6 · Origin: project owner request, 2026-12-24

#### Scenario: Board in any position
- **WHEN** the simulated IMU has a mount rotation of 35° roll, −20° pitch and 90° yaw, and the user does both sweeps
- **THEN** the rotation error is 1° or less, and the residual is below 20 %

#### Scenario: Only one sweep
- **WHEN** the user skips the vertical sweep
- **THEN** the wizard gives no rotation, and the text names the missing sweep

### Requirement: FR-SEN-022 Time offset of the IMU
The wizard SHALL measure the constant time offset between the IMU and the camera from the sweeps, and between the IMU and the microphone from the tap test with 5 taps or more and a median absolute deviation of 2 ms or less. When both offsets differ from the A/V offset by more than 5 ms, the wizard SHALL show the values and SHALL store none.

Priority: S (Should) · Milestone: M13 · Ref: 18 §3, 09 §6.2 · Origin: project owner request, 2026-12-24

#### Scenario: Taps with three devices
- **WHEN** the simulator gives 8 taps with an A/V offset of 14 ms, an IMU offset to the microphone of 6 ms and an IMU rate of 1000 Hz
- **THEN** the measured IMU offset is 6 ± 1 ms, and the clock quality of the stream is `fine`

#### Scenario: Offsets that do not agree
- **WHEN** the sweeps and the taps together give an A/V offset of 25 ms and the stored `av_offset_us` is 14000
- **THEN** the wizard shows 25 ms and 14 ms, asks for a new tap test and stores no offset

### Requirement: FR-SEN-023 IMU metrics at the shot
The core SHALL compute `imu.tremor_8_12_rms`, `imu.sway_vel`, `imu.release_peak_dps` and `imu.cant_deg` for each shot from the IMU in gun axes, in windows that end 20 ms before the shot. With a saturated sample, a gap or the clock quality `coarse`, a metric SHALL have no value.

Priority: S (Should) · Milestone: M13 · Ref: 18 §5, 11 · Origin: project owner request, 2026-12-24

#### Scenario: Tremor in the band
- **WHEN** the pitch rate is a sine of 1.0 °/s at 10 Hz and the yaw rate is 0
- **THEN** `imu.tremor_8_12_rms` is 0.71 ± 0.04 °/s

#### Scenario: Sway outside the band
- **WHEN** the pitch rate is a sine of 1.0 °/s at 3 Hz and the yaw rate is 0
- **THEN** `imu.tremor_8_12_rms` is 0.05 °/s or less

#### Scenario: Movement at the release
- **WHEN** the angular rate is 0 and has one pulse of 8 °/s from 60 to 40 ms before the shot
- **THEN** `imu.release_peak_dps` is 8.0 ± 0.1

#### Scenario: Cant
- **WHEN** the gun has a roll angle of 3° against the level position in the last second
- **THEN** `imu.cant_deg` is 3.0 ± 0.1

#### Scenario: Coarse clock
- **WHEN** the clock quality of the stream is `coarse`
- **THEN** the shot has no IMU metric, and the help text gives the reason
