# 18 — Extensibility and Future Sensors

**Status:** v1 does **not** implement any sensor hardware. *2026-12-25:* the common base (`sensor-streams`) runs with simulated sensors (`19` §4.6). This document defines the extension points that v1 **must** contain, so that sensors can be added later without redesign:
- heart rate and beat-to-beat (RR) intervals
- ECG
- breathing
- gun and body motion (accelerometer, gyroscope), vibration, tremor
- trigger force
- other metrics.

The user's first candidate device is a **Garmin Venu 4** smartwatch.

*Planned 2026-12-24.* The project owner asked for the sensors. Six OpenSpec changes describe the work, in this order: `sensor-streams` (common base), `ble-heart-rate`, `respiration`, `gun-imu`, `trigger-pressure`, `garmin-watch-app`. *Started 2026-12-25:* the owner gave the order for the common base with simulated sensors (`21` Q-SEN-2). ADR-026 (proposed) has the choice of the libraries, and `21` Q-SEN-1 to Q-SEN-12 have the questions for the owner. Prototypes outside the repository checked the BLE link (ADR-026, §9), and §10 has the test of the watch.

---

## 1. Extension points (must exist in v1)

| # | Extension point | Where | v1 deliverable |
|---|---|---|---|
| X1 | **Stream registry**: stream kinds with layout, channels, units, scales, nominal rate and semantic tags | `oosst-core::stream` | Registry with `aim.v1`, `audio.env.v1` and `sys.perf.v1`, **plus** the sensor kinds `hr.bpm.v1`, `hr.rr.v1`, `ecg.v1`, `imu.v1`, `resp.v1`, `trigger.force.v1` and `resp.rate.v1`, with encode/decode tests |
| X2 | **Generic storage of any stream** | `16-data-model-and-storage.md` §4.4, §5 | `stream` / `stream_chunk` tables used by v1 data. Unknown kinds round-trip through export/import. |
| X3 | **Source adapter interface** | `oosst-station::sources` | The camera, audio and simulator adapters implement it, which proves the interface |
| X4 | **Per-stream clock model** | `oosst-core::sensor::clock` | The audio has its own model (`09` §2.1). *Added 2026-12-25 (FR-SEN-003):* the generic model for the sensors (§3). |
| X5 | **Shot-context analyzers (metric plugins)** | `oosst-core::metrics` | All v1 metrics are implemented as analyzers in a registry, keyed by metric id (§5) |
| X6 | **Generic timeline lanes in the UI** | `oosst-web` History (replay) | v1 shows lanes for distance, X/Y, speed and audio envelope through the generic lane component, so any stream can be plotted |
| X7 | **Live channel per stream** | `17-api-and-protocol.md` `sensor.<kind>` | Channel mechanism generic. *Added 2026-12-25 (FR-SEN-005):* codes 0x10 to 0x16 for the sensor kinds (`17` §3.5.4). |
| X8 | **Browser ingest path** | Protocol message `sensor.announce` + binary channel codes 0x10+ (`17` §3.5, reserved) | The station checks the message and answers `not_implemented` |
| X9 | **Device manager UI pattern** | Settings → Camera → Devices | Camera, microphone and sensors are shown as devices with status (§7) |

## 2. Source adapter interface (native)

```rust
trait SourceAdapter {
    fn kind(&self) -> SourceKind;                       // Camera, Audio, BleHeartRate, PolarPmd, Serial, AntPlus, FileImport, Simulator…
    fn discover(&self) -> Vec<DeviceInfo>;              // id, name, transport, capabilities
    fn open(&mut self, dev: &DeviceId, cfg: &SourceConfig) -> Result<Vec<StreamDescriptor>>;
    fn start(&mut self, sink: StreamSink) -> Result<()>;// pushes StreamSample batches (non-blocking)
    fn stop(&mut self);
    fn status(&self) -> SourceStatus;                   // connected, battery, signal, errors
    fn controls(&self) -> Vec<ControlDescriptor>;       // generic controls (rate, range…), same model as camera controls
}

struct StreamDescriptor { kind: StreamKindId, channels: Vec<Channel>, rate_hz: Option<f64>, layout: Layout, meta: Json }
struct StreamSample { stream: StreamHandle, t_src: Option<i64 /*device time, ns*/>, t_host_us: i64 /*arrival*/, values: SampleValues }
```

- All sources, including camera and audio, give their devices, status, controls and streams through this interface. Each sensor adapter also delivers its data through it (`open`, `start`, `stop`). Routing: camera frames go to the vision worker, audio to the DSP thread, low-rate sensor samples directly to the session actor (`14` §3). Derived samples and events always end up in the session actor.
- **Transports to support in later milestones:**
  - Bluetooth LE GATT, through a cross-platform BLE central library (`btleplug`, ADR-026).
  - USB serial (`serialport`), for DIY microcontroller sensors.
  - ANT+ through a USB ANT stick (native only, optional).
  - File import (FIT, CSV).
  - A **browser bridge** (§6).
- Implementation (v1): `oosst_station::sources::SourceAdapter` has `kind`, `discover`, `status`, `controls` and `streams` (the stream descriptors). `discover` and `controls` return an error instead of an empty list, so a failure is visible (A10). `CameraSource`, `AudioSource` and `SimulatorSource` implement it. They call the same device functions as the device endpoints. `GET /api/v1/devices/sources` (`17` §4.1) lists the inputs through the interface. `open`, `start` and `stop` are not in this trait. *Refined 2026-12-25 (decision 1 of the change `sensor-streams`):* they come with the trait `SensorAdapter` in `oosst_station::sensors`, and the camera and the microphone do not get them. The sensor manager runs each selected sensor on a thread of its own, and `SensorSource` lists each sensor through `SourceAdapter`. Reasons:
  - The camera has this boundary already: `open_source` opens a camera as a `FrameSource`, `next_frame` gives each frame, and a drop closes the camera. V4L2, Media Foundation and the simulator (also for a replay) implement it. The microphone has it in `AudioService` with one period sink for the native, the ALSA and the simulated input.
  - A frame of some MB, a sample at 48 kHz and a sensor record of some bytes need different queues and threads (`14` §3). One stream sink for all three adds work to the real-time threads and gives the user nothing.
  - The supervisors of the camera and the microphone (retry each second, watchdog, FR-CAP-008) use the state of their own pipeline.

## 3. Clock synchronisation for sensors

Every sensor stream is mapped to the session clock by a **per-stream clock model** (X4):
- **Device timestamps available** (for example Polar PMD frames carry sensor time): fit `t_session = a + b·t_device` by robust regression. Use the **lower envelope** of (arrival − device time), because transport latency is positive and variable. Refit continuously over a 60 s window. Store the residual.
- **No device timestamps** (for example the standard BLE Heart Rate Measurement): t = arrival time − the typical transport latency (configurable, default 30 ms for BLE notifications). Mark the stream as `coarse` (±50 ms).
- **RR intervals without a time** *(corrected 2026-12-24)*. A Heart Rate Measurement comes up to one second after its last beat, so the arrival time is not the time of the beat. The sum of the RR intervals gives the distance between the beats. A line through the lower envelope of the arrival times gives their position. In a simulation, the width of the error band was 15 ms (median) after 20 min and 31 ms after 2 min. A constant delay in the sensor stays unknown (`ble-heart-rate`, design decision 4).
- **Device with an answer to a time request** (USB serial): the pair with the smallest round trip gives the offset, as in `17` §3.8. The expected error is 1.5 ms or less (synthetic test).
- **Camera and IMU**: the angular rate and the aim velocity show the same movement. Their cross-correlation gives the offset to the camera without a tap (`gun-imu`, design decision 2).
- **Event-based alignment.** This is the most accurate method for gun-mounted sensors. The **tap test** (`09-shot-detection-and-av-sync.md` §6.2) also produces a spike in a gun-mounted accelerometer. At 1000 Hz, one tap gives the offset to about 1 ms, and the median of 5 or more taps is better (*corrected 2026-12-24*: a sub-millisecond offset is not verified). The wizard reuses the same procedure.
- **Post-hoc imports** (FIT files): align by wall clock (UTC), then refine by cross-correlation of heart rate with any live HR stream if one is available, else offer manual nudging in the timeline.
- *Implementation (2026-12-25, FR-SEN-003):* `SensorClock` has the methods `round_trip`, `arrival_envelope` and `arrival`. Each time pair is a limit: a frame arrives after its last sample, and the device gets a request after the station sent it. The model takes the mean of all lines that keep the limits, with a drift of ±500 ppm or less. `StreamClock` gives the times of one stream; they never go back. The rules for a jump, a restart and the quality class are in the comments of the module and in the change `sensor-streams`, design decision 3.
- The stream's clock metadata (method, offset, drift, residual) is stored in `stream.clock_json`. Analyzers use it to decide whether a metric is valid. For example, cardiac phase at the shot requires a residual ≤ 10 ms. With the standard Heart Rate Service this is a relative phase, because the constant delay of the sensor is not known.

## 4. Device notes (research summary, 2026; Garmin rows and ADC data checked again on 2026-12-24)

| Device | Live data to a laptop | Path | Notes |
|---|---|---|---|
| **Garmin Venu 4** (also Venu 3) | Heart rate in **BPM**, over standard BLE (Heart Rate Service 0x180D), also during an activity | "Broadcast Heart Rate" on the watch. Each BLE central can read it. | The [manual](https://www8.garmin.com/manuals/webhelp/GUID-2CF5620C-E585-4E0A-9CC3-9565533EEE4D/EN-US/Venu_4_OM_EN-US.pdf) shows a Bluetooth and an ANT+ symbol for the broadcast. **RR intervals over BLE: probably not, not verified for the Venu 4.** The reports are from [another watch](https://forums.garmin.com/sports-fitness/running-multisport/f/forerunner-745/243411/broadcast-heart-rate-r-r-intervals) and from a [wrist band](https://wearablesignal.com/garmin-cirqa-hrv-tracking/); the band sends RR over ANT+. The service has no field for respiration. Update rate and pairing need: not verified. |
| Garmin Venu 4 + Connect IQ app (API level 6.0) | Beat intervals in ms, respiration rate as a number, accelerometer and gyroscope in blocks of 1 to 4 s | **Watch app writes to a GATT server on the station.** *(Corrected 2026-12-24: a phone relay is not necessary.)* The app has the [BLE central role only](https://developer.garmin.com/connect-iq/api-docs/Toybox/BluetoothLowEnergy.html) and writes 20 bytes at most. So the station is the peripheral. | A web request through the phone needs HTTPS, so a LAN station is not reachable. The respiration rate is slow, and its accuracy for a standing shooter is not verified. Change `garmin-watch-app`. **Lowest priority**, after a test on the watch. |
| Garmin FIT files | Beat intervals (`hrv`), HR, respiration rate (`enhanced_respiration_rate`), … (post-hoc) | Import the activity FIT file. The watch needs "Log HRV". The content for a Venu 4 is not verified. | The [licence of the FIT SDK](https://github.com/garmin/fit-python-sdk/blob/main/LICENSE.txt) (section 2 d) does not agree with the AGPL, so the station needs another parser (Q-SEN-10). Alignment per §3. |
| **Polar H10** chest strap | HR + **RR** (1 Hz, standard HRS); **ECG 130 Hz**; accelerometer 25, 50, 100 or 200 Hz (±2, ±4 or ±8 g) ([vendor document](https://github.com/polarofficial/polar-ble-sdk/blob/master/documentation/products/PolarH10.md), read 2026-12-25) | HRS through any BLE central. ECG and accelerometer through Polar's PMD service, which has a published protocol specification. | **Recommended first sensor for cardiac-phase analysis.** It can serve [two Bluetooth receivers at one time](https://support.polar.com/e_manuals/h10-heart-rate-sensor/polar-h10-user-manual-english/sensor-settings.htm), so a phone can stay connected. The accelerometer also gives chest movement, from which breathing can be derived; this is not verified for a standing shooter. |
| Polar Verity Sense, Movesense | HR, PPG/ECG, IMU | BLE (standard HRS + vendor services) | Alternatives. The [Movesense HR2](https://www.movesense.com/specifications/) (9.4 g) has the standard heart rate service, RR intervals, an ECG and an IMU (read 2026-12-25). |
| Other chest straps with Bluetooth, for example Coospo H6 or H808S and Magene H64 | HR + RR | Standard HRS | About 20 to 30 USD. The RR intervals come from [comparisons](https://knowledgelib.io/fitness/wearables/heart-rate-monitor-chest-straps/2026) and shop pages, not from a data sheet: **not verified**. The device card shows if a strap sends RR intervals (FR-SEN-011). |
| **DIY gun IMU** (ESP32/nRF52 + IMU such as BMI270, ICM-42688-P or LSM6DSV16X) | Accelerometer and gyroscope at 200–1000 Hz | USB serial first (1000 Hz), BLE GATT later (400 Hz) | Tremor, vibration, cant, movement at the release. The recoil goes above ±16 g (not measured). Candidates with links: change `gun-imu`. |
| **DIY trigger force** (load cell + ADC ≥ 500 SPS, for example ADS1220 with up to 2000 SPS) | Force in N, 500–2000 Hz | USB serial first, BLE later | An HX711 (≤ 80 SPS) and a NAU7802 (≤ 320 SPS) are too slow for detailed pull profiles. The range must be 20 N or more. Hardware not decided (Q-SEN-5). A **trigger contact switch** could become an additional, exact shot-trigger source. Safety rules and candidates: change `trigger-pressure`. |
| Respiration belt (for example a strain or inductive belt) | Breathing waveform 10–50 Hz | BLE or USB (vendor-specific) | Or derive breathing from the H10 accelerometer or from ECG (EDR) |

**Recommended integration order** *(changed 2026-12-24)*:
1. Common base with simulated sensors (`sensor-streams`).
2. Standard BLE Heart Rate Service (`ble-heart-rate`). This covers the Garmin Venu 4 broadcast (BPM) and chest straps (BPM + RR).
3. Respiration rate from RR intervals, then a waveform from a belt (`respiration`).
4. DIY gun IMU over USB serial (`gun-imu`).
5. DIY trigger force over USB serial (`trigger-pressure`). It can use the same board as the IMU.
6. Connect IQ app and FIT import (`garmin-watch-app`), after a test on the watch.
7. Later, without a change yet: Polar PMD (ECG and accelerometer). An ANT+ stick is not planned: the certification program ended on 2025-06-30, and we found no maintained Rust crate.

**Respiration accuracy.** RR intervals give only a rate over about 60 s, and only below half of the heart rate. They cannot show the breath hold before a shot. Only a waveform sensor can show the hold. We found no validation for standing shooters.

## 5. Shot-context analyzers (metric plugins)

```rust
trait ShotAnalyzer {
    fn id(&self) -> &'static str;                         // e.g. "core.classic", "hr.cardiac_phase"
    fn required_streams(&self) -> &[StreamKindId];        // analyzer runs only if available & clock-valid
    fn windows(&self) -> AnalysisWindows;                 // e.g. [-10 s, +2 s] around t_shot
    fn compute(&self, ctx: &ShotContext) -> Vec<Metric>;  // Metric { key, value, unit, quality }
}
```

- Analyzers are pure functions of the shot context: time-windowed slices of the required streams, target geometry, previous shots and parameters. They run in the core, so they are available both natively and in WASM.
- All v1 metrics (`11-metrics-and-analytics.md`) are implemented as analyzers. This proves the mechanism.
- Metric keys are namespaced and registered with a display name, unit, format and help text. The UI shows any registered metric as a shot-table column, a statistic or a correlation axis **without UI code changes**.
- Implementation (v1): `oosst_core::metrics::ShotAnalyzer` has `id`, `required_streams`, `window` and `compute`. `ShotContext` holds the inputs and computes each shared window sum one time. `metrics::ANALYZERS` is the registry. The core metric keys are not namespaced, because stored rows use them; new analyzers use namespaced keys (for example `hr.bpm_at_shot`).
- The stream registry (X1) is `oosst_core::stream::descriptors()`: kind id, layout, record size, rate, tags and channels (name, storage type, unit, scale, tags).

**Planned future analyzers** (from sports-science literature; see appendix C):

| Key | Definition | Needs |
|---|---|---|
| `hr.bpm_at_shot` | Mean HR over [−5 s, 0] | HR |
| `hr.delta_10s` | HR(−1 s) − HR(−10 s) | HR |
| `hr.cardiac_phase_pct` | (t_shot − t_last_R) / RR_current × 100. The studies do not agree: Helin 1987 found the diastole for champions; Konttinen 2003 found good results from 0 to 50 % and from 70 to 99 % of the RR interval. The results from 50 to 70 % were weaker. | RR or ECG, clock residual ≤ 10 ms |
| `resp.level_at_shot_pct`, `resp.hold_s` | Lung level at the shot (0 = out, 100 = in); duration of the breath hold before the shot | Respiration waveform |
| `imu.tremor_8_12_rms` | Band-limited 8–12 Hz RMS of angular velocity over the last 1 s before the shot (physiological tremor band) | Gun IMU |
| `imu.sway_vel` | Mean angular sway velocity in the last 1 s | Gun IMU |
| `imu.cant_deg` | Mean cant (roll) of the gun during the hold | Gun IMU |
| `imu.release_peak_dps` | Largest change of the angular rate in the last 100 ms | Gun IMU |
| `trigger.pull_ms`, `trigger.peak_n`, `trigger.jump_pct`, `trigger.hold_150ms_pct` | Pull duration (from 10 % of peak to release), peak force, the largest rise in 50 ms, and the force that stays 0.15 s after the shot | Trigger force |
| `aim.pulse_coupling` | Coherence between aim-trace oscillation and the RR rhythm | Aim + RR |

## 6. Browser bridge (future)

The Chrome Web Bluetooth and Web Serial APIs let a browser connect to sensors. Uses:
- When the station runs on a machine without usable Bluetooth.
- When a sensor should pair with the coach's device.

Message format (reserved in v1):

```
C→S {"type":"sensor.announce","data":{"stream_kind":"hr.bpm.v1","device":{…},"channel_code":16}}
C→S binary 0x10+: samples with client timestamps (µs, client clock), layout in 17 §3.5
```

The station converts client timestamps to the session clock using the `ping/pong` clock-offset estimate (`17-api-and-protocol.md` §3.8) and marks the stream `coarse`.

Constraints:
- Web Bluetooth requires a **secure context**: localhost, or HTTPS with a trusted certificate.
- On **Linux**, Chrome's Web Bluetooth needs an experimental flag.
- [Firefox and Safari](https://caniuse.com/web-bluetooth) do not have Web Bluetooth.
- Native BLE in the station is therefore the primary path. The bridge is secondary.

## 7. UI implications (designed in v1, populated later)

- **Settings → Camera → Devices:** a list of sources (camera, microphone, sensors) with status, battery, signal, controls and clock quality.
  *Implementation (2026-11-24, FR-EXT-006):* the section shows one card per source of `GET /api/v1/devices/sources`: the connection state, battery and signal when the source reports them, errors, the devices with their transport and availability, the streams with their rates, and the number of controls. A new source kind needs no UI change. The camera section below and Settings → Sound keep the device selection and the control editing. The card of a sensor also shows the clock quality, the lost samples and the selection (*2026-12-25*, FR-SEN-006).
- **Live views:** the Live and Coach views can show the newest values of the selected sensors (FR-SEN-009).
- **History (replay):** a timeline lane per stream, aligned to the shot (§1 X6); per-shot metric cards; correlation of any metric with score.
- **Privacy:** physiological data is local only. Only the role `owner` gets the physiological streams (FR-SEN-040). A `.oosst` export has them only when the owner selects this (NFR-SEC-006).
  *Planned (NFR-SEC-007, `ble-heart-rate`):* the shooter gives consent before the first recording. Only the role `owner` receives the data by default. The exports also leave out the metrics with the namespace `hr` or `resp`.

## 8. Wire protocol for microcontroller sensors

The IMU and the trigger force sensor use one protocol, `oosst.sensor.v1`, so the choice of the microcontroller stays open. The reference is `17` §7 (FR-SEN-007). Summary:
- The first transport is a USB serial port (CDC ACM) with COBS frames. A BLE service is a later option.
- Each frame has a type, a sequence number, the device time in µs, a length and a CRC-32.
- The device describes its streams in a `hello` message with the kind ids of §1 X1.
- The station sends only time requests and stream settings. No message moves a part of a gun.

## 9. Tests of the BLE link without a radio (checked 2026-12-25)

| Level | Method | Runs where | What it proves |
|---|---|---|---|
| 1 | A fake transport behind the trait of the adapter | Each system, normal `cargo test` | The logic: scan filter, reconnect, states, queue |
| 2 | A simulated service `org.bluez` on a private D-Bus. `DBUS_SYSTEM_BUS_ADDRESS` selects this bus | Linux without root and without a kernel module | The real adapter code with `btleplug` and `libdbus` |
| 3 | BlueZ with emulated controllers (`hci_vhci` and `btvirt`) | A Linux VM with root | The complete way with the real Bluetooth service, two roles, pairing |

- **Level 2.** `python-dbusmock` has a BlueZ template, but the [template](https://github.com/martinpitt/python-dbusmock/blob/main/dbusmock/templates/bluez5.py) has no GATT service and no characteristic (read 2026-12-25). So the project needs its own simulated service. A prototype in Rust with `zbus`, which is already in the workspace, has about 150 lines. It also ran on Ubuntu 22.04 with `dbus` 1.12.20, without root. It gave the central one adapter and one heart rate strap. The central found it, connected, read 0x2A38, got notifications of 0x2A37, saw the loss and connected again. The prototype also separated the states "no bus", "no Bluetooth service", "no permission", "no adapter" and "adapter off".
- A test must set `DBUS_SYSTEM_BUS_ADDRESS` to a private bus before it starts the adapter. Without it, the test uses the real radio of the computer.
- **CI.** The [package list](https://github.com/actions/runner-images/blob/main/images/ubuntu/Ubuntu2204-Readme.md) of the GitHub runner `ubuntu-22.04` (image 20261213.390.1) has `dbus` 1.12.20, so level 2 needs no installation. It has no `bluez` and no `libdbus-1-dev`; the static build does not need them.
- **Level 3.** Ubuntu 22.04 has `btvirt` in the package `bluez-tests`. The kernel of the runner (6.8.0-1077-azure) has the modules `bluetooth` and `hci_vhci` only in the package `linux-modules-extra-6.8.0-1077-azure` (71 MB). A prototype ran in an Ubuntu 22.04 VM with this kernel and BlueZ 5.64: a simulated strap on one controller, and the central on the other. We did not try it on a real runner, and a runner with a newer kernel needs the package of that kernel.
  - Use `btvirt -L -l2` (Low Energy only). With dual-mode controllers, BlueZ did not find the services of the strap.
  - Set `Channels = 1` in the group `[GATT]` of `/etc/bluetooth/main.conf`. Without it, a read got no answer.
  - Start the scan before the strap. `btvirt` sends an advertisement only once, when a scan or an advertisement starts.
  - Delete `/var/lib/bluetooth/*` in the VM between the tests, because BlueZ keeps the services of the earlier strap.
- **Recommendation:** levels 1 and 2 in the CI, level 3 in the Ubuntu VM before a release.

## 10. Ten-minute test of the Garmin watch (no code)

The test answers the open points of the Garmin Venu 4 (§4). It needs the watch and a phone with a generic BLE tool, for example nRF Connect. Do not record the names or addresses of other devices.

1. Put on the watch. Leave its normal connection to the phone on.
2. On the watch, open Settings > Health & Wellness > Wrist Heart Rate > Broadcast Heart Rate and start the broadcast ([manual](https://www8.garmin.com/manuals/webhelp/GUID-2CF5620C-E585-4E0A-9CC3-9565533EEE4D/EN-US/Venu_4_OM_EN-US.pdf), page 85).
3. In the BLE tool, start a scan with the filter "Heart Rate" (0x180D). Write down if the watch is in the list.
4. If it is not in the list, open Activities > Running > Virtual Run on the watch. Do not start the timer. Scan again.
5. Connect. Write down if the watch or the phone asks for a pairing.
6. Read "Body Sensor Location" (0x2A38).
7. Turn on the notifications of "Heart Rate Measurement" (0x2A37). Count the notifications in 30 s.
8. Look at the raw value. The first byte is the flags byte. RR intervals are present when the second hexadecimal digit from the right is odd, for example `10` or `16`. Watch it for 1 min while you sit still.
9. Connect a second phone or a tablet in the same way. Write down if both get notifications.
10. Start an activity with the setting "Broadcast Heart Rate" on. Write down if the notifications continue.
11. Go away until the connection stops, then come back. Write down if the watch is in the scan list again without a new start of the broadcast.
12. Stop the broadcast. If you started an activity, discard it.

| Point | Result | Meaning for the project |
|---|---|---|
| Found with the plain broadcast (step 3) | | The user documentation gets the shorter way |
| Found only with an activity (step 4) | | The user documentation names the activity |
| Pairing asked (step 5) | | The station needs a pairing function (`ble-heart-rate` design decision 8) |
| Sensor location (step 6); 2 = wrist | | The station selects "wrist" without a question |
| Notifications in 30 s (step 7) | | The limits of the live value and of `hr.delta_10s` |
| Flags byte, RR present (step 8) | | With RR, the watch app is not necessary for beat intervals |
| Two receivers at one time (step 9) | | The phone can stay connected during a session |
| Broadcast continues in an activity (step 10) | | The user can record an activity and shoot |
| Found again after the loss (step 11) | | The automatic reconnect works |
| Phone connection of the watch stays on | | Only information for the user |

**Without a phone tool.** The same steps work on the Raspberry Pi with `bluetoothctl`. Remove the block first with `echo 0 | sudo tee /sys/class/rfkill/rfkill0/soft`, and write `1` at the end. The commands are: `bluetoothctl`, `menu scan`, `uuids 0x180d`, `back`, `scan le`, `connect <address>`, `menu gatt`, `select-attribute 00002a37-0000-1000-8000-00805f9b34fb`, `notify on`.
