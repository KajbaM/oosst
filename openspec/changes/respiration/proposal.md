## Why
The project owner wants respiration data and breath work. A common technique is a breath hold before the release. We did not verify a source for its best length. A coach wants to see how long the hold is and at which lung level the shot occurs.

A respiration **rate** and a respiration **waveform** answer different questions. The rate shows calm or stress between the shots. Only a waveform shows the hold before the shot.

## Sources

| Source | Gives | Use around the shot | State |
|---|---|---|---|
| Chest belt with a stretch or force sensor on a microcontroller (`oosst.sensor.v1`) | Waveform, 25 Hz or more | Yes | Hardware not decided |
| Accelerometer of a chest strap, for example the Polar H10 (25 to 200 Hz) | Waveform with body movement in it | Possible, not verified for a standing shooter | Later: it needs a vendor service. It is the cheapest waveform without new hardware for a user of this strap |
| RR intervals of a chest sensor (heart rate rises when we inhale) | Rate over 60 s | No | This change |
| Garmin Venu 4 | Rate only, a slow value | No | Not over Bluetooth out of the box. `garmin-watch-app` |

## What Changes
- FR-SEN-016: respiration sources, their priority and a quality flag for each value.
- FR-SEN-017: a rate from the RR intervals, with strict limits.
- FR-SEN-018: breath metrics at the shot from a waveform: hold time and lung level.
- FR-SEN-019: a respiration lane with the breath holds.

## Out of scope
- A breathing pacer (a display that tells the user when to inhale). Q-SEN-8 asks the owner.
- Respiration from the aim trace. The breath moves the aim, but the sway and the approach move it more. We found no validated method.
- Respiration rate from the raw optical signal of a watch.

## Impact
Depends on `sensor-streams` and on FR-SEN-012 of `ble-heart-rate`. Capability: `sensors`. Code: `oosst-core` (`sensor::respiration`, analyzers), `web/`. Milestone: M11 for the RR rate, M13 for the waveform.
