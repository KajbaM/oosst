## 1. Loss report

- [x] 1.1 Write the test first: the device link shows the loss while the input closes, also for the stop callback; a requested stop gives no loss (`fr_cap_008_microphone_loss_shows_before_the_input_closes`). Then report the loss before the close (`end_capture`). Verify: `cargo test -p oosst-station`.
- [x] 1.2 Write the test first: with no input, `auto` and `default` are `Missing` (`fr_cap_009_no_input_at_all_is_missing`), and the loss reason says that no input is connected (`fr_cap_008_missing_input_reason_names_the_cause`). Then implement it. Verify: `cargo test -p oosst-core`, `cargo test -p oosst-station`.
- [x] 1.3 Unplug the USB camera with its microphone in the Windows 10 and Windows 11 VMs during audio capture. Verify: the link shows the loss within 1 s of the last audio, and the Windows 11 retries show "no audio input is connected".
  - Result (2026-12-09, release build with the fix): the loss showed after 500 ms (Windows 10) and 502 ms (Windows 11). Before the fix it was 2269 ms and 2018 ms. The Windows 11 retries said "Microphone lost: no audio input is connected", and the presence check showed the input as not connected until the replug.

## 2. Documentation

- [x] 2.1 Add the rule for no input at all to Q-AUD-1 in docs/21. Verify: `openspec validate --all --strict`.
