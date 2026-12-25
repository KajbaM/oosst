## Why
Heart rate is the first sensor that the project owner wants, with a Garmin Venu 4 for the tests. A coach wants to see the heart rate before each shot, and the place of the shot in the heart cycle. Studies do not agree about the best place in the cycle, so the product shows the data and gives no advice:
- Six champions released during the diastole ([Helin 1987](https://pubmed.ncbi.nlm.nih.gov/3580727/), 9 persons).
- Twenty non-elite rifle shooters had average or better results from 0 to 50 % and from 70 to 99 % of the RR interval, and weaker results from 50 to 70 % ([Konttinen 2003](https://pubmed.ncbi.nlm.nih.gov/14768841/)).

The standard Bluetooth Heart Rate Service covers the watch and most chest straps with one adapter.

## What the Garmin Venu 4 gives without an app

| Data | Out of the box | Evidence |
|---|---|---|
| Heart rate over Bluetooth | Yes, with "Broadcast Heart Rate" | The [Venu 4 manual](https://www8.garmin.com/manuals/webhelp/GUID-2CF5620C-E585-4E0A-9CC3-9565533EEE4D/EN-US/Venu_4_OM_EN-US.pdf) (pages 7 and 85) shows a Bluetooth and an ANT+ symbol for the broadcast. The [Garmin support list](https://support.garmin.com/en-US/?faq=Zj1947s6pqAHzBCAhLhrC9) names the Venu 4 for Bluetooth; we read the list through a search result, because the page refuses automated reads |
| Broadcast during an activity | Yes, with the activity setting "Broadcast Heart Rate" | Same manual, page 31 |
| RR intervals over Bluetooth | Probably not. **Not verified for the Venu 4** | Users report none on [another Garmin watch](https://forums.garmin.com/sports-fitness/running-multisport/f/forerunner-745/243411/broadcast-heart-rate-r-r-intervals) and on a [Garmin wrist band](https://wearablesignal.com/garmin-cirqa-hrv-tracking/) |
| Respiration rate over Bluetooth | No | The Heart Rate Service has no field for it. The manual shows respiration only on the watch |
| Broadcast without the activity timer | Not verified. Another Garmin watch sent its heart rate only after the user opened the activity "Virtual Run", without a start of the timer | [Test of a Forerunner 245](https://github.com/laris-co/pulse-heartrate-ble-issue273) (2026). The Venu 4 also has this activity (manual, page 16) |
| Update rate, pairing need, connections at one time | Not verified | Test task 7.1 |

## What Changes
- FR-SEN-011: a BLE adapter for the Heart Rate Service (0x180D) with heart rate and, when the sensor sends them, RR intervals.
- FR-SEN-012: beat times from the RR intervals.
- FR-SEN-013: heart rate metrics at the shot.
- FR-SEN-014: the place of the shot in the heart cycle, only from a chest sensor with RR intervals.
- FR-SEN-015: a session view of the shots in the heart cycle.
- NFR-SEC-006 (modified): exports also leave out the metrics that come from physiological data.
- NFR-SEC-007 (new): physiological data only with the consent of the shooter, only for the owner by default, with its own delete.

## Out of scope
- ECG and the vendor services of chest straps. They are a later change of M13.
- ANT+. The certification program [ended on 2025-06-30](https://thisisant.developer.garmin.com/pages/business/go-ant/levels-and-benefits/index.html), and it needs a USB stick.
- Web Bluetooth in the browser (`docs/design/18` §6).
- A medical statement. The product shows training data and does not detect a health problem.

## Impact
Depends on `sensor-streams`. Capabilities: `sensors`, `nfr-security`. Code: `oosst-core` (`sensor::heart`, analyzers), `oosst-station` (BLE adapter, roles, exports), `web/`. Dependency: `btleplug` (ADR-026, proposed). Milestone: M11.
