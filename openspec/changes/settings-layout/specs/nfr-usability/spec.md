## MODIFIED Requirements

### Requirement: NFR-USA-003 All main actions are reachable by keyboard
The main actions SHALL be reachable by keyboard: the Tab key SHALL reach each view tab with a visible focus ring, and the session, target, replay and view actions SHALL have keyboard shortcuts. The user SHALL be able to change each shortcut, and the UI SHALL list the shortcuts.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user presses Tab in the Live view until the Settings tab has the focus, and then presses Enter
- **THEN** the focused tab has a solid outline, and the Settings view opens with the heading "Camera" of its first group

#### Scenario: Shortcuts are listed and configurable
- **WHEN** the user presses `?`, selects "Change shortcut: Cycle zoom modes" and presses `x`
- **THEN** the "Keyboard shortcuts" dialog lists each action with its key, `x` cycles the zoom, the binding is stored in `oosst.v1.view.ui.shortcuts`, and "Reset defaults" gives `Z` back

#### Scenario: Session actions have default keys
- **WHEN** the user opens the shortcut list with the default bindings
- **THEN** it has `P` for pause and resume, `U` for undo of the last shot, `N` for the next phase, `V` for preview mode, `Alt+N` for a new session and `Ctrl+O` to open a session from History
