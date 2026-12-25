## Why
The project owner tests with a Garmin Venu 4 and asked for a watch app when the data is not available out of the box. The research shows:

| Data of the Venu 4 | Out of the box | With an own Connect IQ app |
|---|---|---|
| Heart rate over Bluetooth | Yes (`ble-heart-rate`) | Yes |
| Beat-to-beat intervals over Bluetooth | Probably not; not verified | Yes: [`HeartRateData.heartBeatIntervals`](https://developer.garmin.com/connect-iq/api-docs/Toybox/Sensor/HeartRateData.html) in ms; the page lists the Venu 4 |
| Respiration rate, live | No | Yes, as a number: [`ActivityMonitor.Info.respirationRate`](https://developer.garmin.com/connect-iq/api-docs/Toybox/ActivityMonitor/Info.html); the page lists the Venu 4. The update rate is not documented |
| Respiration waveform | No | No API found |
| Acceleration and angular rate of the wrist | No | Yes: [`Sensor.registerSensorDataListener`](https://developer.garmin.com/connect-iq/api-docs/Toybox/Sensor.html), in blocks of 1 to 4 s. The largest rate of the Venu 4 is not documented; the app can ask for it |
| Beat intervals and respiration after the session | Yes, in the FIT file with "Log HRV" on (the content for a Venu 4 is not verified) | — |

So an app is necessary for live beat intervals and a live respiration rate. The Venu 4 has the Connect IQ [API level 6.0](https://developer.garmin.com/connect-iq/compatible-devices/).

## What Changes
- FR-SEN-029: the station receives data of a watch app over Bluetooth, as a GATT server.
- FR-SEN-030: the pairing of a watch with a code.
- FR-SEN-031: the watch app: heart rate, beat intervals and respiration rate, without a phone and without the internet.
- FR-SEN-032: import of a FIT file after the session, as the fallback without an app.

## Decision gate
Task 1 tests the watch before any product code. The work stops when one of these results comes:
- The broadcast of the watch already has RR intervals, and the owner does not need the respiration rate.
- The respiration rate of the app does not follow a counted breath (task 1.3).
- The watch cannot keep a connection to the station for 30 min.

Then only the FIT import (group 6) stays, if the owner wants it.

## Out of scope
- An app for a phone, an account, a cloud service or the Connect IQ store. The first version is only for a manual installation on the watch.
- Wrist movement as a gun movement. The wrist without the gun hand has no relation to the gun; the gun hand has the IMU of `gun-imu`.
- Other watch models.

## Impact
Depends on `sensor-streams`, `ble-heart-rate` (privacy rules, metrics) and `respiration` (flags of the rate). Capability: `sensors`. Code: a new folder for the watch app, `oosst-station` (GATT server). Dependency: `bluer` or own code on `zbus` on Linux (not a part of ADR-026; the choice comes after group 1). Milestone: M13.
