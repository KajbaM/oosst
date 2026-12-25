## Context
`imu.v1` has 12 bytes for each sample: three accelerations and three angular rates as `i16`, with the scales in `meta_json`. The wire protocol `oosst.sensor.v1` transports it.

## Sampling rate

| Signal | Frequency or duration | Necessary rate |
|---|---|---|
| Sway | below 4 Hz | 25 Hz |
| Tremor | 8 to 12 Hz | 100 Hz |
| Movement at the release | tens of ms | 200 Hz or more |
| Dry-fire click and tap as a time mark | about 1 ms or less (not measured) | 1000 Hz, for a time error of about 1 ms |
| Recoil | the peak is above the range of a normal IMU (not measured) | Not a goal |

The default is 1000 Hz over USB and 400 Hz over BLE. 1000 Hz needs 96 kbit/s without the protocol overhead. The [Nordic table](https://docs.nordicsemi.com/bundle/sds_s140/page/SDS/s1xx/ble_data_throughput/ble_data_throughput.html) gives 192 kbit/s for one link with a 7.5 ms interval, but a PC or a Raspberry Pi often selects a longer interval. So BLE at 1000 Hz is not a safe default.

**Noise.** A gyroscope with 2.8 mdps/√Hz has a noise of about 5.6 mdps in the 4 Hz band around 10 Hz. This is an angle of about 1.6 µrad, or 0.016 mm on a target at 10 m. So the noise is no limit for the tremor measurement.

## Hardware candidates
The data is from the linked documents. We did not test a part.

| Class | Example | Data | For | Against |
|---|---|---|---|---|
| Small board with IMU, USB and BLE | [Seeed XIAO nRF52840 Sense](https://docs.zephyrproject.org/latest/boards/seeed/xiao_ble/doc/index.html) | 21 × 17.5 mm, LSM6DS3TR-C | One part, no solder work, USB and BLE | Weight without a cable about 4 g from one distributor (not verified) |
| Microcontroller board and IMU breakout | [ICM-42688-P](https://invensense.tdk.com/products/icm-42688-p/) | ±16 g, ±2000 °/s, up to 32 kHz, 2.8 mdps/√Hz | Low noise, clock input | Two boards and wires on the gun |
| Same | [BMI270](https://www.bosch-sensortec.com/products/motion-sensors/imus/bmi270/) | Accelerometer to 1600 Hz, gyroscope to 6400 Hz | Common, low power | Needs a configuration file at the start |
| Same | [LSM6DSV16X](https://www.st.com/en/mems-and-sensors/lsm6dsv16x.html) | ±16 g, ±4000 °/s, up to 7.68 kHz, 2.8 mdps/√Hz | Largest rate range | Same as above |
| Finished BLE module | [Movesense HR2](https://www.movesense.com/specifications/) | 9.4 g, IMU with 9 axes, protocol of the vendor (read 2026-12-25) | Small, with a battery, no firmware work | One adapter for each vendor; the rate over BLE is not in the page |
| Finished module, USB or BLE | [WitMotion WT901BLECL](https://cdn.robotshop.com/rbm/f83835f4-5e29-4ee0-9cc2-e49300031503/b/bf5c1f59-3b36-40a4-a5f0-e5a0eea52565/a8cd29da_wt901blecl-datasheet.pdf) | 200 Hz at most (data sheet, through a search result, 2026-12-25) | No own hardware and no firmware | 200 Hz is the lower limit of FR-SEN-020: sufficient for sway and tremor, not for the click; protocol of the vendor |

**Recommendation:** start with the small USB board class for the tests. The camera cable is already on the gun, and USB gives the best clock. BLE with a battery is a second step. No finished module that we found (2026-12-25) has a documented rate of 1000 Hz. So the small USB board needs our firmware, but no own circuit board.

## Decisions

### 1. Alignment of the axes with the camera
The user cannot mount a board parallel to the bore. The calibration wizard already asks for slow horizontal and vertical sweeps. In the same time, the aim velocity (mm/s divided by the distance) and the angular rate describe one movement. The core finds the rotation between both with a least-squares fit. Gravity in the still part gives the vertical.
- The board can have any position.
- The result has a residual. Above 20 % of the movement, the wizard refuses it.
- The rotation is in `meta_json`. The raw samples stay in the axes of the sensor (A9).

### 2. Time alignment
- The clock model of FR-SEN-003 (`round_trip`) removes the drift.
- The constant offset to the camera comes from the largest cross-correlation of the angular rate and the aim velocity in the sweeps.
- The constant offset to the microphone comes from the tap test (FR-CAL-006). A tap gives a peak in the acceleration and a sound at the same instant. The rule is equal to the A/V rule: 5 taps or more, and a median absolute deviation of 2 ms or less.
- Both results must agree with `av_offset_us` within 5 ms. If they do not agree, the wizard shows the three values and stores nothing. This gives an independent check of the A/V offset.

### 3. Metrics
All windows end 20 ms before the shot. The mechanical click then does not go into the values.
- `imu.tremor_8_12_rms`: RMS of the angular rate across the bore (pitch and yaw) from 8 to 12 Hz, in °/s. Window of 1 s with a Hann weight.
- `imu.sway_vel`: mean angular speed across the bore in the last 1 s, in °/s.
- `imu.release_peak_dps`: the largest difference from the mean angular rate of the second before, in the last 100 ms, in °/s.
- `imu.cant_deg`: mean roll angle in the last 1 s against the level position of the wizard, in °.
- The sample is saturated when a value is at the end of the `i16` range. A metric with a saturated sample has no value.

### 4. Weight and position
The mass must be small and near the camera, because it changes the balance. The user documentation gives these rules:
1. Mount the sensor only on an unloaded gun.
2. Keep each part away from the action, the trigger and the sights.
3. Use the sensor in training only, and remove it before a competition.

The rules for pistol say that during a competition the pistol must not be connected with another device (rule 8.4.1.3 f in the [Edition 2025, first print](https://www.tiroalcorcon.com/wp-content/uploads/2026/01/PISTOL_ISSF2026.pdf)).

## Risks
- The recoil can go above the range and can loosen the mount. Live fire is a hardware test, not a promise.
- The movement of the arm without a rotation is not in the gyroscope, but it is in the camera. At 10 m, 1 mm/s of arm movement is only 0.006 °/s, so the effect on the alignment is small.
