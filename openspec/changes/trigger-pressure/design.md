## Safety comes first
1. Work on the trigger only with an unloaded gun.
2. The sensor adds mass and thickness to the trigger. Mass on a trigger can make an unwanted release more probable when the gun falls. The distance for the finger also changes.
3. The sensor has no contact to the sear, the safety or the inner parts. It is on the outer side of the trigger shoe only, or it is a separate shoe.
4. The cable must not be able to pull the trigger or to catch on a part.
5. The default use is dry fire. Q-SEN-5 asks the owner about live fire.
6. The station never sends a command that moves a part (FR-SEN-007).

**Competition.** The ISSF pistol rules say that during a competition the pistol must not be connected with another device (rule 8.4.1.3 f, [Edition 2025, first print](https://www.tiroalcorcon.com/wp-content/uploads/2026/01/PISTOL_ISSF2026.pdf)), and that the minimum trigger weight must be kept during the competition (8.4.2). The user removes the sensor and checks the trigger weight again. We did not check the third print of the rules.

## What the station needs from a sensor

| Property | Need | Reason |
|---|---|---|
| Range | 20 N or more | A 10 m air pistol has a minimum of 500 g (4.9 N, from a [secondary source](https://en.wikipedia.org/wiki/ISSF_10_meter_air_pistol)). Other guns need more, and the finger presses harder after the release |
| Noise | 0.02 N or less at 1000 Hz | 0.4 % of 4.9 N. An assumption, to verify |
| Rate | 1000 Hz (500 Hz minimum) | Time of the release to 1 ms; the pull has details below 20 ms |
| Delay in the ADC | Constant and known | A digital filter moves the curve against the shot time |
| Thickness | As small as possible | Finger position |

## Sensor classes and candidates
The data is from the linked documents. We did not test a part.

| Class | Example | Data | For | Against |
|---|---|---|---|---|
| Small load button | [FUTEK LLB130](https://www.futek.com/store/load-cells/load-button/subminiature-load-button-LLB130) | Capacities 9.8 N, 22.2 N, 44.5 N; about 7.9 mm × 3.3 mm | True force, small error | Cost, thin wires, needs an ADC with a low noise |
| Digital force sensor | [Honeywell FMA](https://automation.honeywell.com/us/en/products/sensing-solutions/sensors/force-sensors/microforce-fma-series) | 5, 15 and 25 N; SPI or I2C; ±2 % of the range | No separate ADC, compensated | The output rate is not verified |
| Thin film | [FlexiForce A201](https://www.tekscan.com/products-solutions/force-sensors/a201) | 0.203 mm thick; ranges 4.4 N, 111 N, 445 N; hysteresis below 4.5 % of the range (distributor data) | Does not change the shoe much | 4.4 N is below the force of a 500 g trigger, and 111 N is a coarse range; drift |
| Force resistor (FSR) | Several | No data checked | Cheap, thin | Shows a change, not a force in N |
| Strain gauge on an own shoe | Custom part | — | Best position of the finger | Mechanical work for each gun |

**ADC for a load cell**

| Part | Rate | Result |
|---|---|---|
| [HX711](https://www.mouser.com/datasheet/2/737/adafruit_hx711_24_bit_adc-3517150.pdf) | 10 or 80 samples/s | Too slow |
| [NAU7802](https://cdn.sparkfun.com/assets/e/c/8/7/6/NAU7802_Data_Sheet_V1.7.pdf) | up to 320 samples/s | Too slow for the default, sufficient for a first test |
| [ADS1220](https://www.ti.com/lit/gpn/ads1220) | up to 2000 samples/s (turbo mode) | Suitable |
| [ADS131M02](https://www.ti.com/product/ADS131M02) | up to 64 000 samples/s, two channels | Suitable, with an average in the firmware |

**Ready USB interfaces for a load cell** (no own circuit; read 2026-12-25)

| Example | Data | Result |
|---|---|---|
| [Interface DIG-USB-F](https://www.interfaceforce.com/products/quickship/dig-usb-f-fast-usb-output-module/) | Up to 4800 samples/s, 13 bits without noise, virtual serial port, 51 × 55 × 20 mm | Suitable for the bench test 6.2. The rate for the 13 bits and the price are not in the page |
| [Mantracourt DSCUSB](https://www.scribd.com/document/731898135/dscusb-standard-manual) | Up to 200 samples/s (search result) | Too slow |

Such an interface does not send `oosst.sensor.v1`, and it is too large for the gun. Use it only to record a file on the bench, before we make a circuit. The product gets no adapter for it.

**Recommendation:** a small load button of about 22 N in a removable shoe with an ADS1220, on the same USB board as the IMU. The thin film is the second choice when the shoe is too thick. The owner decides (Q-SEN-5).

## Decisions

### 1. Counts to newtons in the station
The device sends `i32` counts. The core converts them with `force = (counts − zero_counts) / counts_per_n` and stores `trigger.force.v1` in N as f32. `meta_json` keeps `zero_counts` and `counts_per_n`. A 24-bit count can thus be calculated back with an error of one count or less, so a later calibration can apply to an old session (A9). A device that sends N directly has `counts_per_n` 1.

### 2. Calibration
- Zero: 2 s without a finger. The standard deviation must be 0.05 N or less.
- Weight: a known mass hangs on the trigger shoe of the unloaded gun, in the direction of the pull, or the shoe lies on a table with the mass on it. A mass of 500 g is 4.903 N.
- The calibration belongs to the equipment profile. The sensor drifts with the temperature, so the station measures the zero again between the shots: the median of a time of 1 s below 0.2 N. It stores this value as an event and does not change stored samples.

### 3. Metrics
F_r is the largest force from 50 ms before the shot to the shot.
- `trigger.peak_n` is F_r.
- `trigger.pull_ms` is the time from the last rise above 10 % of F_r to the shot.
- `trigger.jump_pct` is the largest rise in 50 ms in the last 500 ms, in % of F_r. A smooth pull has a small value. It replaces the planned key `trigger.smoothness`, which had no definition.
- `trigger.hold_150ms_pct` is the mean force from 140 to 160 ms after the shot, in % of F_r. The study above gives the time of 0.15 s.

The metrics need the clock quality `medium` or better. The tap test with a tap on the trigger shoe is not allowed; the offset comes from the round trip of the wire protocol, and from the IMU when it is on the same board.

### 4. No target value
The product shows the pull and its relation to the score. It does not tell a correct force curve.

## Risks
- A finger pulls at different places of the shoe. A single small button then shows less than the true force. The test 6.2 measures it.
- The sensor changes the feeling of the trigger. Training with the sensor can be different from the match.
