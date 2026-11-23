## MODIFIED Requirements

### Requirement: FR-SET-001 Settings UI validated by the served JSON Schema
The settings forms SHALL take the fields, ranges and defaults from the generated settings JSON Schema, which is equal to the schema that the station serves at `/api/v1/settings/schema`, SHALL check each input with the core validator before they send it, and each schema key SHALL have a UI control or a documented exemption (coverage test).

Priority: M (Must) · Milestone: M5–M9 · Ref: 14 §6, 19 §6 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user opens the "D1 · threshold blob" form, types an even opening kernel, then types valid values and selects Apply
- **THEN** the form shows the schema default and range ("Default 7. Range 0 to 50."), the core validator refuses the even kernel with an alert and Apply stays disabled, and after Apply `GET /api/v1/settings/app` has the new values; "Reset group to defaults" gives the defaults back

#### Scenario: One schema for the station and the UI
- **WHEN** `cargo xtask ci` runs
- **THEN** it fails when `web/src/generated/settings.schema.json` is not equal to the schema of the core settings, which the station serves

#### Scenario: Station refuses an invalid patch
- **WHEN** a client sends `PATCH /api/v1/settings/app` with `gate.min_confidence` 2
- **THEN** the station answers 400 with an error that names the maximum, and the stored settings do not change

#### Scenario: Every setting is wired
- **WHEN** the settings coverage test runs
- **THEN** each key in the served settings schema has a UI control or a documented exemption, and the test fails for a key with neither

### Requirement: FR-SET-002 Camera page with dynamic controls (slider + number +…
The camera settings SHALL show a control panel made from the control list of the selected camera: an integer control has a slider, a number input, the minimum, maximum, default and current values and a reset to the default. Each change SHALL be written to the device and read back.

Priority: M (Must) · Milestone: M6 · Ref: 13 §7.1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the simulated camera of `testdata/scenarios/e2e_devices.json` is selected and the user opens Settings (E2E-08)
- **THEN** the panel shows "10 CONTROLS" with a widget for each control kind (int, bool, menu, int menu, button, bitmask), a value typed in the Brightness number input is written to the device and read back, and the value is stored and shown again after a reload

#### Scenario: Integer control row
- **WHEN** the panel shows an integer control
- **THEN** the row has a slider, a number input, the text "<minimum> – <maximum> · default <default> · current <current>" and a Reset button that sets the default

#### Scenario: Disabled control and read-back difference
- **WHEN** a control is read-only or inactive, or the device keeps another value than the requested value
- **THEN** the control is disabled with the reason, for example "Inactive while Auto Exposure is on", or the row shows an amber mark "The camera kept <actual> instead of <requested>"

### Requirement: FR-SET-003 Microphone page (meter, thresholds, gates, fingerprint, event log, A/V)
The Settings page SHALL have a microphone section with the input device, the level meter with the noise floor and trigger lines, the 5 s envelope, the threshold, the refractory time and the A/V offset, the gates per fire mode, "Learn my shot" and the recent trigger decisions.

Priority: M (Must) · Milestone: M6 · Ref: 13 §7.2 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station audio status has a noise floor of −48 dBFS, a trigger of −28 dBFS, one accepted and one rejected event and 2 training shots of the fire mode `air`, and the user opens Settings
- **THEN** the meter shows "Noise floor −48.0 dBFS" and "Trigger −28.0 dBFS" with their markers, one accepted and one rejected candidate dot, the list "Recent trigger decisions" with "REJECTED · Too quiet (neighbour)", the fire mode `air`, and a disabled "Learn my shot (2)" button

#### Scenario: Gates and thresholds apply live
- **WHEN** the user clears the gate "cartridge G5" or sets "Max rise (G2)" to 4.5
- **THEN** the station settings have `shot.gates.cartridge.G5` false or `audio.max_rise_ms` 4.5, the audio preset shows `custom`, and a value outside the schema range is not sent

### Requirement: FR-SET-004 Detection page (methods, fusion, parameters, debug preview, stats)
The Settings page SHALL have a detection section with the fusion and method choice, the detector parameters, the debug preview and the measured cost of each detector.

Priority: M (Must) · Milestone: M6 · Ref: 13 §7.3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user selects Cascade, Single detector or Consensus and the methods in the "Detection methods" panel
- **THEN** the station stores `detector.fusion`, `detector.primary`, `detector.consensus_set`, `detector.cascade_refine` and `detector.cascade_fallback`, D4 is not offered because the station does not build it, the last voter of the consensus cannot be removed, and "Reset to defaults" gives the defaults back

#### Scenario: Detection cost
- **WHEN** the camera performance report has the detection counters of each method
- **THEN** the "Detection cost" status shows the fusion, the number of detection calls, the time per call and, per built method, the share of use and the mean time, and an alert shows the share of frames that fail the confidence gate when it is more than 30 %

#### Scenario: Fixed threshold editor
- **WHEN** the user selects the threshold mode `fixed`
- **THEN** the page shows "Dark threshold" with a slider and a number input with the schema range 0 to 255 and the default 80, a value above 255 is set to 255 on commit, and "Reset threshold to default" gives 80

#### Scenario: D2 and D3 parameters are editable
- **WHEN** the user changes a D2 or D3 parameter in Settings, Detection
- **THEN** the station validates it against the settings schema range, applies it on the next frame and the page shows the read-back value

#### Scenario: Debug preview overlay
- **WHEN** the user selects a debug view mode on the Detection page
- **THEN** the preview shows the matching debug overlay from the station debug channel
