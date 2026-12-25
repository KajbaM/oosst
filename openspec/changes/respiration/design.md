## Context
`resp.v1` is a uniform waveform (f32). `resp.rate.v1` from `sensor-streams` is a rate in breaths/min with flags. Both are physiological data, so NFR-SEC-006 and NFR-SEC-007 apply.

## Accuracy: what we know and what we do not know
- A rate from an ECG of healthy persons had a median absolute error of about 0.9 breaths/min in [one study with a single-lead ECG](https://www.nature.com/articles/s41598-023-50470-0). That method uses the shape of the ECG. A rate from RR intervals only is weaker.
- The RR method cannot find a breath rate above half of the heart rate. The [2024 guideline for heart rate studies](https://onlinelibrary.wiley.com/doi/10.1111/psyp.14604) calls this cardiac aliasing.
- During a breath hold there is no breathing frequency. A method that always gives a number then gives a wrong number. This is our conclusion, not a result of a study.
- A shooter holds the breath for some seconds in each minute. So a 60 s window always has holds in it. The rate describes the time between the shots, not the shot.
- The RR intervals of a Polar H10 were compared with gas exchange for 21 persons on a bicycle: r = 0.85, standard error 4.2 breaths/min ([Sensors 2022, 22, 7156](https://www.mdpi.com/1424-8220/22/19/7156); abstract read through a search result, 2026-12-25). An error of this size hides most differences between the shots of a calm shooter.
- We found no validation study of the RR method or of a watch rate for standing shooters with a raised arm. The accuracy is **not verified** for our use.
- Users of other Garmin watches report a rate that does not follow the real breath ([forum](https://forums.garmin.com/outdoor-recreation/outdoor-recreation/f/epix-2/311594/is-respiration-rate-not-working)). An [independent comparison](http://www.muscleoxygentraining.com/2022/09/respiratory-rate-metrics-ecg-vs-hrv.html) also found problems.

## Decisions

### 1. Quality is part of each value
Flags of `resp.rate.v1`: bits 0 to 1 are the source (0 not known, 1 waveform, 2 RR intervals, 3 device value). Bit 2 is "low quality". The UI shows the source with the number. When no source fulfils its limits, the UI shows "no data", not an old number.

### 2. Priority of the sources
Waveform, then RR intervals, then the device value. The station stores all of them. Only the displayed rate uses the priority.

### 3. Rate from RR intervals
- Input: the RR chain of FR-SEN-012 of the last 60 s, sampled at 4 Hz, without the mean and the trend.
- Output: the largest peak of the spectrum between 0.10 and 0.50 Hz (6 to 30 breaths/min).
- No value when one of these conditions is true: less than 45 s of a chain; the peak has less than 50 % of the power of the band; the rate is above 45 % of the heart rate; the sensor is not on the chest.
- The core calculates it (A2). The numbers are settings with these defaults, because no data for shooters exists.

### 4. Breath metrics need a waveform
- The breath amplitude A is the median of (top − bottom) of the breaths in the 60 s before the shot. At least 3 breaths are necessary.
- `resp.hold_s`: the time from the start of the still part to the shot. The still part is the longest time directly before the shot in which each window of 1 s has a range of 0.15 · A or less. A still part shorter than 1.5 s gives 0, because the turn of a normal breath is also still for about 1 s. At 6 breaths/min the turn can last 2.5 s, so a short hold is not certain at such a slow breath.
- `resp.level_at_shot_pct`: 0 % is the median bottom, 100 % is the median top of these breaths. It replaces the planned key `resp.phase_at_shot`, because a phase has no meaning in a hold.
- `resp.rate_before_shot`: the rate at the last value before the shot.
- A belt has a delay below 100 ms on a serial link. The metrics need the clock quality `medium` or better.

### 5. Way for the data of the Garmin watch *(added 2026-12-25)*
The Heart Rate Service has no field for respiration, so the watch needs another way. The order is:
1. RR intervals of a chest strap. No watch app is necessary.
2. The watch app that writes to the station (`garmin-watch-app`, path A), only if test 1.3 there shows that the rate follows a counted breath.
3. FIT import after the session, as a fallback.

A phone as a bridge is rejected (`garmin-watch-app`, paths D and E). None of these ways gives a waveform, so none of them can show a breath hold. For the hold, test the accelerometer of a chest strap before a belt.

### 6. No advice
The product shows the hold time and its relation to the score with the existing correlation view (FR-MET-006). It does not tell a "correct" hold time.

## Risks
- A belt slides on the clothes, and the level moves slowly. The metric uses only the last 60 s to limit this.
- The belt is one more device for the shooter. The RR rate is the only source without new hardware for a user with a chest strap.
