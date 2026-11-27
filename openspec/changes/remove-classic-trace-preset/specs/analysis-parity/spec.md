## MODIFIED Requirements

### Requirement: FR-PAR-002 Colour-interval model
The core SHALL colour each trace sample by its time relative to the shot with a before-shot colour, an after-shot colour and an ordered list of intervals {begin_ms, end_ms, colour}, where a later interval wins in an overlap. The core SHALL have one preset, "OOSST default". A stored preset value `classic` SHALL load as "OOSST default" (`21` Q-UX-2).

Priority: M (Must) · Milestone: M5 · Ref: 13 §10.2 · Origin: `oosst-spec/docs/03-analysis-feature-set.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the core colours a trace with the shot at 2.0 s and the control time 1 s with the "OOSST default" preset
- **THEN** a sample at 0.999999 s is green, 1.0 s to 1.749999 s yellow, from 1.75 s blue, 2.0 s to 2.999999 s red and from 3.0 s magenta; without a shot every sample is green; and the legend is "Before", "-1 to -0.25 s", "-0.25 to 0 s", "0 to +1 s", "After +1 s"

#### Scenario: Classic preset
- **WHEN** the station loads stored settings with `display.trace_color_preset` = `classic`, or a client has `oosst.v1.view.live.trace_palette` = `classic` in localStorage
- **THEN** the trace uses the "OOSST default" preset (blue from −0.25 s, magenta after +1 s), the station saves `oosst_default` from then on and logs the migration, and the "Trace colors" select offers no `classic` option

#### Scenario: Custom colour intervals
- **WHEN** the user adds an interval begin_ms -300, end_ms 0 with a colour
- **THEN** the trace uses that colour for samples in the interval, and the preset is saved per client

#### Scenario: Colour-vision-safe palette
- **WHEN** the user selects the CVD palette
- **THEN** every interval colour comes from the CVD-safe palette

#### Scenario: Invalid custom colours
- **WHEN** a custom interval has begin_ms not below end_ms, or a colour that is not a hex colour
- **THEN** the core validation refuses the colour model

#### Scenario: Trace heading
- **WHEN** `display.trace_heading_ms` is above 0 (default 0 = off, maximum 500)
- **THEN** the newest part of the live trace of that length is drawn at double width
