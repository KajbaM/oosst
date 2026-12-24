# Appendix C — Research Sources

These are the sources consulted while writing this specification (October 2026). Where a fact in the spec depends on a source, the relevant document cites it as "Appendix C". Some vendor pages change often, so manuals were retrieved through the Internet Archive where noted.

## C.1 ISSF rules (targets, scoring, event formats)
- **ISSF Rule Book, Edition 2025 (Third Print 10/2026), effective 19 October 2026.** Index: https://www.issf-sports.org/rules. PDF: https://backoffice.issf-sports.org/getfile.aspx?mod=docf&pane=1&inst=455&file=ISSF-Rule-Book-2026-Edition-2025-Third-Print-10-2026-Effective-19-October-2026.pdf
  - Rule 6.3.3: scoring (full ring and decimal; each ring divided into ten decimal zones; maximum 10.9).
  - Rule 6.3.4.1–6.3.4.6: target dimensions (300 m, 50 m rifle, 10 m AR, 25 m RF, 25/50 m precision, 10 m AP).
  - Rule 6.4.6.1: target-centre heights.
  - Rule 6.11.x: competition procedures and event formats.
  - Rule 6.17.x: finals.
  - Rules 7.4.6 and 8.4.x: ammunition and calibres.
- The "Rules for Paper Target Scoring" annex (referenced by rule 6.3.1.1) **could not be retrieved**. This affects open questions Q-SCO-1, -2 and -4.

## C.2 Optical trainers and comparable products
- Public product documentation and user manuals of commercial optical shooting trainers were read for the functional inventory of `03`. They are not cited by name (NFR-MAIN-007).
- Forum discussions on trainer sampling rates (unverified claims).
- Comparable product categories (trigger-force sensors, IMU-only trainers, shot cameras, electronic scoring targets): vendor sites, summarised by category in `03` §11.
- Molinero-Martín et al. (2026), heart rate during simulated matches with an optical trainer: https://pmc.ncbi.nlm.nih.gov/articles/PMC13334438/

## C.3 Browser and WASM capabilities (ADR-001)
- **Chromium source** (chromium.googlesource.com):
  - `media/base/limits.h` (kMaxFramesPerSecond).
  - `media/capture/video/linux/v4l2_capture_delegate.cc` (supported V4L2 formats, controls, MJPEG preference).
  - `media/capture/video/win/video_capture_device_mf_win.cc` and `capability_list_win.cc` (MF formats, controls, mode matching).
- MDN Web Docs: MediaTrackConstraints (frameRate, resizeMode), MediaStreamTrackProcessor, VideoFrame (timestamp, copyTo), HTMLVideoElement.requestVideoFrameCallback, AudioContext.getOutputTimestamp / baseLatency / outputLatency, AudioWorklet, Secure contexts, SharedArrayBuffer security requirements, Storage quotas and eviction, Origin Private File System, File System Access API.
- W3C and WICG specs: mediacapture-main, mediacapture-transform (https://w3c.github.io/mediacapture-transform), WebCodecs, video-rvfc (https://wicg.github.io/video-rvfc), Web Audio API.
- Firefox Bugzilla:
  - #1749532 and #1991617 (MediaStreamTrackProcessor not shipped).
  - #1994562 (legacy breakout box retired).
  - #1800882 and #1919367 (rVFC shipped).
  - #1908245 (captureTime).
  - #1935256 (possible rVFC throttling, unconfirmed).
- web.dev: COOP/COEP cross-origin isolation (https://web.dev/articles/coop-coep).
- v8.dev: WebAssembly SIMD (https://v8.dev/features/simd). webassembly.org/features.
- OpenCV.js build variants: https://docs.opencv.org (tutorial_js_setup).
- SQLite WASM: https://sqlite.org/wasm (OPFS VFS options). wa-sqlite: https://github.com/rhashimoto/wa-sqlite
- Tauri v2 docs: https://v2.tauri.app. Issues #14656, #15277, #6559, #15755 (WebKitGTK/WebView2 media and worker problems).
- Electron release timelines: https://www.electronjs.org/docs/latest/tutorial/electron-timelines
- Web Bluetooth implementation status: https://github.com/WebBluetoothCG/web-bluetooth (implementation-status.md). Chrome: https://developer.chrome.com/docs/capabilities/bluetooth
- PipeWire configuration (`pipewire.conf(5)`): https://docs.pipewire.org

## C.4 Sensors (`18`)
- Garmin, devices that broadcast heart rate: https://support.garmin.com/en-US/?faq=Zj1947s6pqAHzBCAhLhrC9
- Bluetooth SIG Heart Rate Service 1.0: https://www.bluetooth.com/specifications/specs/heart-rate-service-1-0/
- Community test of a Garmin wrist band, not of the Venu 4 (BLE broadcast without RR; ANT+ with RR): https://wearablesignal.com/garmin-cirqa-hrv-tracking/
- Garmin Venu 4 Owner's Manual (broadcast, activity setting, "Log HRV"): https://www8.garmin.com/manuals/webhelp/GUID-2CF5620C-E585-4E0A-9CC3-9565533EEE4D/EN-US/Venu_4_OM_EN-US.pdf
- Garmin Connect IQ agreement: https://developer.garmin.com/downloads/connect-iq/sdks/agreement.html. FIT SDK licence: https://github.com/garmin/fit-python-sdk/blob/main/LICENSE.txt
- Garmin Connect IQ API (developer.garmin.com/connect-iq/api-docs/Toybox/…): Sensor, SensorHistory, Complications, BluetoothLowEnergy, Communications.
- Garmin FIT SDK: https://developer.garmin.com/fit/overview/
- Polar BLE SDK and H10 documentation: https://github.com/polarofficial/polar-ble-sdk (documentation/products/PolarH10.md, technical_documentation).
- btleplug: https://github.com/deviceplug/btleplug. SimpleBLE: https://github.com/simpleble/simpleble (BUSL licence; avoid for OSI-licensed builds).
- Espressif ESP-IDF Bluetooth API: https://docs.espressif.com/projects/esp-idf/en/stable/esp32/api-reference/bluetooth/index.html

## C.5 Sports science (future analyzers)
- Konttinen & Lyytinen (2003). Cardiac cycle and shot timing in rifle shooters. PubMed 14768841.
- Helin et al. (1987). Timing of the triggering action in relation to the cardiac cycle. PubMed 3580727.
- Liu et al. (2024). Hand tremors and air pistol performance. PubMed 38676055.
- Liao et al. (2025). Trigger force and pistol motion of air pistol shooters. PubMed 40641463.
- Mononen et al. (2007). Postural sway and aim-point stability vs. score. PubMed 17394480.
- Laaksonen et al. (2018). Review: physiology and biathlon shooting. PubMed 30450247.
- Köykkä et al. (2022). Shooting-technical factors. PubMed 34699638.
- McAuley & Marsden (2000). Physiological and pathological tremor (8–12 Hz component). PubMed 10908186.
- Morrison & Newell (2000). Cardiac mechanical events and physiological tremor. PubMed 10727916.

## C.6 Earlier prototypes (internal; no access needed)
These are the five prototypes (Splatt, Splatt2, Splatt3, OOSST, OOSST2), analysed in `02-legacy-analysis-and-lessons.md`. Their code is **not** required to build OOSST from this spec.
