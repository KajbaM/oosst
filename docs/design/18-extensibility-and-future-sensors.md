# 18 — Extensibility and Future Sensors

**Status:** v1 does **not** implement any sensors. This document defines the extension points that v1 **must** contain, so that sensors can be added later without redesign:
- heart rate and beat-to-beat (RR) intervals
- ECG
- breathing
- gun and body motion (accelerometer, gyroscope), vibration, tremor
- trigger force
- other metrics.

The user's first candidate device is a **Garmin Venu 4** smartwatch.

---

## 1. Extension points (must exist in v1)

| # | Extension point | Where | v1 deliverable |
|---|---|---|---|
| X1 | **Stream registry**: stream kinds with layout, channels, units, scales, nominal rate and semantic tags | `oosst-core::stream` | Registry with `aim.v1`, `audio.env.v1` and `sys.perf.v1`, **plus** the reserved kinds `hr.bpm.v1`, `hr.rr.v1`, `ecg.v1`, `imu.v1`, `resp.v1` and `trigger.force.v1`, with encode/decode tests |
| X2 | **Generic storage of any stream** | `16-data-model-and-storage.md` §4.4, §5 | `stream` / `stream_chunk` tables used by v1 data. Unknown kinds round-trip through export/import. |
| X3 | **Source adapter interface** | `oosst-station::sources` | The camera, audio and simulator adapters implement it, which proves the interface |
| X4 | **Per-stream clock model** | `oosst-core::sync` | Used by audio in v1. Generic for other sources. |
| X5 | **Shot-context analyzers (metric plugins)** | `oosst-core::metrics` | All v1 metrics are implemented as analyzers in a registry, keyed by metric id (§5) |
| X6 | **Generic timeline lanes in the UI** | `oosst-web` Replay/Analysis | v1 shows lanes for distance, X/Y, speed and audio envelope through the generic lane component, so any stream can be plotted |
| X7 | **Live channel per stream** | `17-api-and-protocol.md` `sensor.<kind>` | Channel mechanism generic. Codes 0x10+ reserved. |
| X8 | **Browser ingest path** | Protocol message `sensor.announce` + binary channel codes 0x10+ (`17` §3.5, reserved) | Message schema defined, not implemented |
| X9 | **Device manager UI pattern** | Settings → Devices | Camera and microphone are shown as devices with status, which is the same UI later used for sensors |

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

- All adapters, including camera and audio, deliver data through this interface. It is the only way data enters the system. Routing: camera frames go to the vision worker, audio to the DSP thread, low-rate sensor samples directly to the session actor (`14` §3). Derived samples and events always end up in the session actor.
- **Transports to support in later milestones:**
  - Bluetooth LE GATT, through a cross-platform BLE central library, for example `btleplug`.
  - USB serial (`serialport`), for DIY microcontroller sensors.
  - ANT+ through a USB ANT stick (native only, optional).
  - File import (FIT, CSV).
  - A **browser bridge** (§6).
- Implementation (v1): `oosst_station::sources::SourceAdapter` has `kind`, `discover`, `status`, `controls` and `streams` (the stream descriptors). `discover` and `controls` return an error instead of an empty list, so a failure is visible (A10). `CameraSource`, `AudioSource` and `SimulatorSource` implement it. They call the same device functions as the device endpoints. `GET /api/v1/devices/sources` (`17` §4.1) lists the inputs through the interface. `open`, `start` and `stop` are not in the trait yet: the camera pipeline and the audio service still start and stop the capture, so the real-time threads do not change.

## 3. Clock synchronisation for sensors

Every sensor stream is mapped to the session clock by a **per-stream clock model** (X4):
- **Device timestamps available** (for example Polar PMD frames carry sensor time): fit `t_session = a + b·t_device` by robust regression. Use the **lower envelope** of (arrival − device time), because transport latency is positive and variable. Refit continuously over a 60 s window. Store the residual.
- **No device timestamps** (for example the standard BLE Heart Rate Measurement): t = arrival time − the typical transport latency (configurable, default 30 ms for BLE notifications). Mark the stream as `coarse` (±50 ms).
- **Event-based alignment.** This is the most accurate method for gun-mounted sensors. The **tap test** (`09-shot-detection-and-av-sync.md` §6.2) also produces a spike in a gun-mounted accelerometer. Cross-correlating the accelerometer spike with the audio onset gives a sub-millisecond offset. The wizard reuses the same procedure.
- **Post-hoc imports** (FIT files): align by wall clock (UTC), then refine by cross-correlation of heart rate with any live HR stream if one is available, else offer manual nudging in the timeline.
- The stream's clock metadata (method, offset, drift, residual) is stored in `stream.clock_json`. Analyzers use it to decide whether a metric is valid. For example, cardiac phase at the shot requires a residual ≤ 10 ms.

## 4. Device notes (research summary, 2026)

| Device | Live data to a laptop | Path | Notes |
|---|---|---|---|
| **Garmin Venu 4** (also Venu 3) | Heart rate **BPM only**, about 1 Hz | "Broadcast heart rate" is open and unauthenticated. Over standard BLE (Heart Rate Service 0x180D) it is readable by any BLE central, native or Chrome Web Bluetooth. | Over **BLE the watch broadcast carries no RR intervals**. Its simultaneous **ANT+** broadcast does include beat timing, so a USB ANT+ stick can give RR natively. Sources: Garmin support "Devices that broadcast heart rate data"; community tests. |
| Garmin Venu 4 + Connect IQ app | Accelerometer, gyroscope and heart-beat intervals (sensor listener; rates device-dependent) | Only through a **phone relay**: `Communications.transmit()` to a companion phone app, then the network to the station. The watch cannot act as a BLE peripheral for a laptop. | Not real-time and not deterministic (≫ 100 ms). Respiration is available only as a slow breaths/min value, not a waveform. **Lowest priority.** |
| Garmin FIT files | HRV (RR arrays), HR, respiration rate, … (post-hoc) | Import the activity FIT file and parse it with the FIT SDK (JS/C++ SDKs exist) | Good for post-session HRV analysis. Alignment per §3. |
| **Polar H10** chest strap | HR + **RR** (1 Hz, standard HRS); **ECG 130 Hz**; accelerometer 25–200 Hz (±2–8 g) | HRS through any BLE central. ECG and accelerometer through Polar's PMD service, which has a published protocol specification. | **Recommended first sensor for cardiac-phase analysis.** The accelerometer also gives chest movement, from which breathing can be derived. |
| Polar Verity Sense, Movesense | HR, PPG/ECG, IMU | BLE (standard HRS + vendor services) | Alternatives |
| **DIY gun IMU** (ESP32/nRF52 + IMU such as BMI270/ICM-42688) | Accelerometer and gyroscope at 200–1000 Hz | BLE GATT custom service, or USB serial | Tremor, vibration, cant, recoil. Mounted on the gun, so it is also tap-test synchronisable. |
| **DIY trigger force** (load cell + ADC ≥ 500 SPS, for example ADS1220) | Force in N, 500–2000 Hz | BLE or serial | An HX711 (≤ 80 SPS) is too slow for detailed pull profiles. A **trigger contact switch** could become an additional, exact shot-trigger source. |
| Respiration belt (for example a strain or inductive belt) | Breathing waveform 10–50 Hz | BLE or USB (vendor-specific) | Or derive breathing from the H10 accelerometer or from ECG (EDR) |

**Recommended integration order (future milestones):**
1. Standard BLE Heart Rate Service. This covers the Garmin Venu 4 broadcast (BPM) and chest straps (BPM + RR).
2. Polar PMD (ECG and accelerometer).
3. FIT import (Garmin post-hoc HRV).
4. DIY gun IMU and trigger force over BLE or serial.
5. Optional ANT+ stick (Garmin RR live).
6. Optional Connect IQ companion via a phone relay.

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
| `hr.cardiac_phase_pct` | (t_shot − t_last_R) / RR_current × 100. Shooting in the early part of the cardiac cycle is associated with better accuracy (Konttinen & Lyytinen 2003). | RR or ECG, clock residual ≤ 10 ms |
| `resp.phase_at_shot`, `resp.hold_s` | Breathing phase at the shot; duration of the breath hold before the shot | Respiration |
| `imu.tremor_8_12_rms` | Band-limited 8–12 Hz RMS of angular velocity over [−1 s, 0] (physiological tremor band) | Gun IMU |
| `imu.sway_vel` | Mean angular sway velocity in the last 1 s | Gun IMU |
| `imu.cant_deg` | Mean cant (roll) of the gun during the hold | Gun IMU |
| `trigger.pull_ms`, `trigger.peak_n`, `trigger.smoothness` | Pull duration (from 10 % of peak to release), peak force, and the jerk of the force profile | Trigger force |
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
- Native BLE in the station is therefore the primary path. The bridge is secondary.

## 7. UI implications (designed in v1, populated later)

- **Settings → Devices:** a list of sources (camera, microphone, and later sensors) with status, battery, signal, controls and clock quality.
  *Implementation (2026-11-24, FR-EXT-006):* Settings → Devices shows one card per source of `GET /api/v1/devices/sources`: the connection state, battery and signal when the source reports them, errors, the devices with their transport and availability, the streams with their rates, and the number of controls. A new source kind needs no UI change. The camera and microphone sections below keep the device selection and the control editing. Clock quality is not shown yet.
- **Live views:** an optional widget area that shows any live stream's latest value or sparkline (for example "HR 72").
- **Replay/Analysis:** a timeline lane per stream, aligned to the shot (§X6); per-shot metric cards; correlation of any metric with score.
- **Privacy:** physiological data is local only. Exports offer "exclude physiological streams".
