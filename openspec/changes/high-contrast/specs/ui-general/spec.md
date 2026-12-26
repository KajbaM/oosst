## ADDED Requirements

### Requirement: FR-UI-012 High-contrast mode of the operating system
In the high-contrast mode of the operating system (`forced-colors: active`), the UI SHALL show each selected item in the selection colours of the palette, and SHALL keep the colours of legends, bars and marks. The palette SHALL select the dark or the light theme, so the charts are readable. The Theme select SHALL then be disabled with the reason, and the browser SHALL keep the stored theme.

Priority: S (Should) · Milestone: M9 · Ref: 13 §12

#### Scenario: Selected items
- **WHEN** the browser has forced colours and the user opens each main view (`web/e2e/highContrast.spec.ts`)
- **THEN** in each tab list only the selected tab has the background colour `SelectedItem`, and the current tool differs from the other tools

#### Scenario: Legends and bars
- **WHEN** the browser has forced colours
- **THEN** the entries of the trace legend, of the graph key and of the envelope legend have different colours, and the microphone level bar differs from its track

#### Scenario: Theme from the palette
- **WHEN** the stored theme is dark and the forced palette is light, then dark, and then the mode ends
- **THEN** the root element has `data-theme="light"`, then `dark`, the Theme select is disabled during the mode, and after it the stored theme shows and the select is enabled
