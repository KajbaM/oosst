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

- `btleplug` uses the C library `libdbus` on Linux. The feature `vendored` of the crate `dbus` links it statically, so a system without it can start the station. ADR-026 has the measurements and the licence. *Corrected 2026-12-25:* the existing test of the `.deb` reads only the text `Depends: libc6`. It does not see a new dynamic library, so task 4.2 adds a test of the binary.
- The service user `oosst` needs no extra group. *Verified 2026-12-25* on a Raspberry Pi 4 with BlueZ 5.82 (Raspberry Pi OS, Debian 13): as this user, a program can list the devices, turn the adapter on, scan and advertise. The policy file `bluetooth.conf` allows it for each user, as on Ubuntu 24.04 with BlueZ 5.72.
- **Bluetooth can be blocked (rfkill).** The adapter of the test Raspberry Pi was soft-blocked, and the state came back after a restart. The cause is not known. BlueZ then answers only "Failed", and `/dev/rfkill` belongs to `root`, so the station cannot remove the block. The station must read `PowerState` (`off-blocked`) or `/sys/class/rfkill` and show the command for the owner. After the block was removed, BlueZ turned the adapter on without a command.

### 2. BLE is a local device link, not a network connection
A14 and NFR-SEC-002 forbid outbound network connections. A BLE link to a selected sensor has no IP address and no route to the internet, as the USB camera. ADR-026 records this reading. The station connects only to the device that the user selected (FR-SEN-002). The owner must accept it (Q-SEN-3).

### 3. The scan runs only on request
A scan of 15 s starts with "Find sensors" and lists only devices that advertise 0x180D. The station does not write the list to the log or to the disk, because the names of other people's devices are private.
- The station checks the service of each device again. BlueZ joins the filters of all programs on the computer, so a scan of another program can add other devices ([`btleplug` README](https://github.com/deviceplug/btleplug), read 2026-12-25).
- *Corrected 2026-12-25:* BlueZ itself writes the names that it finds to `/var/lib/bluetooth/<adapter>/cache/`. A scan of 15 s without a filter on the test Raspberry Pi made one such file. Only `root` can read or delete it. The station cannot prevent this. The privacy page of the user documentation tells it.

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
- By default only the role `owner` receives `hr.*`, `ecg.*` and `resp.*` data: the live channel, the stored streams and the metrics. Another role gets no message at all, also no `withheld` (FR-SEN-040): the station sends one message for each beat, so the times of the messages are the heart rate.
- A hub that collects `.oosst` files gets no physiological data, because the export leaves it out by default.
- The metrics `hr.*` and `resp.*` are in `shot_metric` rows. Today the export removes only the streams (NFR-SEC-006). This change also removes these rows, the CSV columns, the JSON values and the PDF fields.

- "Delete physiological data" cannot change the backups. The dialog tells this and links to the list of backups.

### 7. States of the Bluetooth link
Each state has its own text for the user. The prototype separated the first five on Linux with a simulated BlueZ service.

| State | Evidence on Linux | Text for the user |
|---|---|---|
| No D-Bus system bus | The connection to the bus fails | Bluetooth is not available on this computer |
| No Bluetooth service | `ServiceUnknown` | Install or start `bluez` |
| No permission | `AccessDenied` | The station has no right to use Bluetooth |
| No adapter | Empty list of adapters | No Bluetooth adapter |
| Adapter off | `Powered` is false | Turn on Bluetooth |
| Adapter blocked | `PowerState` is `off-blocked`, or `/sys/class/rfkill` | Bluetooth is blocked, with the command |

- The D-Bus text of `AccessDenied` contains the command line and the user id. It goes to the log only, not to the UI.
- The `.deb` does not name `bluez` today. It gets `Recommends: bluez`. If the Raspberry Pi image contains `bluez` is not verified.

### 8. Pairing
The Heart Rate Service does not need a pairing for most sensors, and `btleplug` has no function for it. With emulated controllers and BlueZ 5.64, a simulated sensor that asks for encryption did not pair and gave no data, because no program answered the pairing request on either side. The station does not support such a sensor in the first version, and the device card tells it. If test 7.1 shows that the Venu 4 needs a pairing, the user pairs it one time with the Bluetooth settings of the system, or the station gets a pairing agent. This is then a decision for the owner.

### 9. Tests without a radio
`docs/design/18` §9 has the three levels: a fake transport on each system, a simulated BlueZ service on a private D-Bus, and emulated controllers. The CI uses the first two.

## Risks
- The Venu 4 can need a pairing or can allow one connection only. Test 7.1 answers this before the UI text is final.
- Bluetooth and Wi-Fi use one radio chip on a Raspberry Pi 4. Measured on 2026-12-25 with Wi-Fi on 5540 MHz and about 7 pings a second, in two runs with alternating phases of 30 to 40 s. The host was loaded, so single long delays have other causes also.

| Run | Phase | Pings | Lost | p50 | p95 | p99 |
|---|---|---|---|---|---|---|
| 1 | idle | 748 | 0 | 7.3 ms | 10.6 ms | 15.4 ms |
| 1 | scan | 899 | 1 | 7.4 ms | 13.6 ms | 81.9 ms |
| 2 | idle | 1012 | 0 | 6.8 ms | 11.3 ms | 18.8 ms |
| 2 | scan | 915 | 0 | 7.1 ms | 11.2 ms | 18.4 ms |

One of four scan phases in run 1 had delays of about 80 to 100 ms. Run 2 with five scan phases did not repeat this. Wi-Fi on 2.4 GHz and a permanent connection are **not verified** (task 7.4). There the two radios use the same band, so a larger effect is possible. The user documentation recommends 5 GHz.
