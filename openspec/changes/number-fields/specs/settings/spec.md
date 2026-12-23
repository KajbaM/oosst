## MODIFIED Requirements

### Requirement: FR-SET-002 Camera page with dynamic controls
The camera settings SHALL show a control panel made from the control list of the selected camera: an integer control has a slider, a number input, the minimum, maximum, default and current values and a reset to the default. Each change SHALL be written to the device and read back.

Priority: M (Must) · Milestone: M6 · Ref: 13 §7.1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the simulated camera of `testdata/scenarios/e2e_devices.json` is selected and the user opens Settings (E2E-08)
- **THEN** the panel shows "10 CONTROLS" with a widget for each control kind (int, bool, menu, int menu, button, bitmask), a value typed in the Brightness number input is written to the device and read back, and the value is stored and shown again after a reload

#### Scenario: Integer control row
- **WHEN** the panel shows an integer control
- **THEN** the row has a slider, a number input, the text "<minimum> – <maximum> · default <default> · current <current>" and a Reset button that sets the default

#### Scenario: Disabled control and read-back difference
- **WHEN** a control is read-only or inactive, or the device keeps another value than the requested value
- **THEN** the control is disabled with the reason, for example "Inactive while Auto Exposure is on", or the row shows an amber mark "The camera kept <actual> instead of <requested>"

#### Scenario: A value is typed slowly
- **WHEN** the user types −20 for a control with the range −64 to 64, with 200 ms between the keys (`web/src/CameraControls.test.tsx`)
- **THEN** the field shows the typed text, and the camera gets one write with −20 when the user presses Enter or leaves the field
