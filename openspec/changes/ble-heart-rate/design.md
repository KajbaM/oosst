## Context
The [Heart Rate Service](https://www.bluetooth.com/specifications/specs/heart-rate-service-1-0/) has one notification characteristic, Heart Rate Measurement (0x2A37), and an optional Body Sensor Location (0x2A38). A measurement has the heart rate, and optionally the contact state, the energy and RR intervals in units of 1/1024 s. It has no time stamp and no sequence number.

## Decisions

### 1. The station is the BLE central, with `btleplug`
The table compares the options. The versions and licences are from crates.io on 2026-12-24.

| Option | Platforms | Licence | Result |
|---|---|---|---|
| `btleplug` 0.13.7 (2026-12-20) | Linux (BlueZ), Windows | MIT, Apache-2.0, BSD-3-Clause | Selected (proposed). Central role only |
| `bluer` 0.17.4 (2025-06-06) | Linux only | BSD-2-Clause | Needed later for the watch app, because it has the GATT server |
| `bluest` 0.7.0 (2026-12-01) | Linux (through `bluer`), Windows | BSD-2-Clause or Apache-2.0 | Second choice; fewer users |
| SimpleBLE binding | Linux, Windows | Not an OSI licence | Rejected |
| Own code on `zbus` and `windows` | Both | — | Rejected for now: more code to maintain. It has no C library |

- `btleplug` and `bluer` use the C library `libdbus` on Linux. The release `.deb` depends only on `libc6`, and a test checks this. The feature `vendored` of the crate `dbus` links the library statically, so a system without it can start the station. ADR-026 has this condition.
- BlueZ 5.72 on Ubuntu 24.04 allows a D-Bus call to `org.bluez` for each user (policy file `bluetooth.conf`). The service user `oosst` thus needs no extra group there. Raspberry Pi OS is not verified (task 7.4).

### 2. BLE is a local device link, not a network connection
A14 and NFR-SEC-002 forbid outbound network connections. A BLE link to a selected sensor has no IP address and no route to the internet, as the USB camera. ADR-026 records this reading. The station connects only to the device that the user selected (FR-SEN-002). The owner must accept it (Q-SEN-3).

### 3. The scan runs only on request
A scan of 15 s starts with "Find sensors" and lists only devices that advertise 0x180D. The list does not go to the log or to the disk, because the names of other people's devices are private.

### 4. Beat times come from the RR chain
A notification arrives up to one second after its last beat. So an arrival time minus a constant is not a beat time. The sum of the RR intervals gives the distance between the beats with a step of 1/1024 s. The core puts a line through the lower envelope of (arrival − chain time).

We simulated this on 2026-12-24 with 60 random seeds: beats of 800 ± 50 ms, one notification each second, latency 20 to 50 ms and a drift of 50 ppm.

| Length of the chain | Width of the error band, median | Largest width |
|---|---|---|
| 2 min | 31 ms | 133 ms |
| 5 min | 20 ms | 82 ms |
| 20 min | 15 ms | 36 ms |

Results:
- The heart cycle metric needs a chain of 5 min or more and a residual of 10 ms or less. The station calculates it after the session, from the whole chain. The live view does not show it.
- The constant part of the error stays: 19 to 36 ms in the simulation, plus the processing time in the sensor, which is not known. So the metric is a **relative** place in the cycle. Shots of one session are comparable with each other. The UI does not use the words "systole" and "diastole".
- A chain breaks when the RR sum and the arrival times differ by more than 1.5 intervals (a lost notification). Then a new chain starts.
- A sensor on the wrist measures the pulse wave and not the heart signal. The delay of the pulse wave changes with the arm position, and a shooter lifts the arm. So a wrist sensor never gives the heart cycle metric. The station reads the Body Sensor Location; without it, the user selects the place of the sensor.

### 5. Metrics
The keys have a namespace (`docs/design/18` §5): `hr.bpm_at_shot` (mean over 5 s before the shot), `hr.delta_10s` (heart rate at −1 s minus heart rate at −10 s) and `hr.cardiac_phase_pct`. A wrist sensor smooths the heart rate, and the delay is not known. The help text says this.

### 6. Privacy
- The shooter turns the recording on. The setting belongs to the shooter, not to the station, because several shooters can use one station.
- By default only the role `owner` receives `hr.*`, `ecg.*` and `resp.*` data: the live channel, the stored streams and the metrics. The hub already has a message `withheld` for other roles (`docs/design/17` §3.9).
- A hub that collects `.oosst` files gets no physiological data, because the export leaves it out by default.
- The metrics `hr.*` and `resp.*` are in `shot_metric` rows. Today the export removes only the streams (NFR-SEC-006). This change also removes these rows, the CSV columns, the JSON values and the PDF fields.

- "Delete physiological data" cannot change the backups. The dialog tells this and links to the list of backups.

## Risks
- The Venu 4 can need a pairing or can allow one connection only. Test 7.1 answers this before the UI text is final.
- Bluetooth and Wi-Fi share one antenna on a Raspberry Pi 4. The effect on the live view is not verified (task 7.4).
