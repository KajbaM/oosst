## MODIFIED Requirements

### Requirement: FR-UI-003 Configurable keyboard shortcuts and a help overlay
The UI SHALL have keyboard shortcuts with default bindings, a help overlay that lists them, and an editor in the overlay that changes a binding for this browser.

Priority: M (Must) · Milestone: M5 · Ref: 13 §5.1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user presses `?`, selects "Change shortcut: Cycle zoom modes" and presses `x`
- **THEN** the "Keyboard shortcuts" dialog lists each action with its key, the zoom cycle has the key `X`, the binding is stored in `oosst.v1.view.ui.shortcuts`, `x` cycles the zoom and `z` does not, and "Reset defaults" gives `Z` back

#### Scenario: Default bindings
- **WHEN** the user presses `0`, `9`, `Escape`, `z`, `g`, `c` or `s` in the Live view
- **THEN** the target zooms to ring 10 or ring 9, goes back to the fit zoom, cycles the zoom mode, shows the group overlay, changes the trace colours or changes the shot scope

#### Scenario: Typing in a field
- **WHEN** the user types a shortcut key in a text or number field
- **THEN** the shortcut does not run

#### Scenario: Full-screen shortcut
- **WHEN** the user presses F11
- **THEN** the UI toggles full screen, and the help overlay lists the binding

#### Scenario: Ctrl+P opens the PDF report
- **WHEN** a session is open in History and the user presses Ctrl+P (`web/e2e/sessionExport.spec.ts`, `web/src/shortcuts.test.ts`)
- **THEN** the PDF report dialog opens; the help overlay lists Ctrl+P for the report, and in another view the key keeps its browser action

