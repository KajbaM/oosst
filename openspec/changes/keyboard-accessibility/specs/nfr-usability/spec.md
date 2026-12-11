## MODIFIED Requirements

### Requirement: NFR-USA-003 All main actions are reachable by keyboard
The main actions SHALL be reachable by keyboard: the Tab key SHALL reach each view tab with a visible focus ring, and the session, target, replay and view actions SHALL have keyboard shortcuts. The user SHALL be able to change each shortcut, and the UI SHALL list the shortcuts.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user presses Tab in the Live view until the Settings tab has the focus, and then presses Enter
- **THEN** the focused tab has a solid outline, and the Settings view opens with the heading "Camera setup"

#### Scenario: Shortcuts are listed and configurable
- **WHEN** the user presses `?`, selects "Change shortcut: Cycle zoom modes" and presses `x`
- **THEN** the "Keyboard shortcuts" dialog lists each action with its key, `x` cycles the zoom, the binding is stored in `oosst.v1.view.ui.shortcuts`, and "Reset defaults" gives `Z` back

#### Scenario: Session actions have default keys
- **WHEN** the user opens the shortcut list with the default bindings
- **THEN** it has `P` for pause and resume, `U` for undo of the last shot, `N` for the next phase, `V` for preview mode, `Alt+N` for a new session and `Ctrl+O` to open a session from History

#### Scenario: A skip link goes to the main content
- **WHEN** the user presses Tab once at the start of the page in each of the six views, and then presses Enter (`web/e2e/keyboard.spec.ts`)
- **THEN** the link "Skip to main content" shows with the focus ring, the focus goes to the start of the view content, the next Tab goes to a control outside the top bar, and the address does not change

#### Scenario: Each control shows the focus ring and nothing keeps the focus
- **WHEN** the user presses Tab from the start of the page through each of the six views and each of the seven Settings groups, in the dark and in the light theme (`web/e2e/keyboard.spec.ts`)
- **THEN** each focused element has a solid outline of at least 2 px in the colour of `--c-amber-50`, the focus leaves the page at the end, and Shift+Tab goes through the same controls in the reverse order

#### Scenario: The focus ring has contrast
- **WHEN** the test computes the contrast of `--c-amber-50` on `--surface`, `--panel`, `--n-07` and `--n-10` in both themes (`web/src/themeTokens.test.ts`)
- **THEN** each ratio is at least 3:1

#### Scenario: Arrow keys move in a tab list
- **WHEN** a view tab has the focus and the user presses ArrowRight, End, ArrowRight, ArrowLeft and Home (`web/e2e/keyboard.spec.ts`)
- **THEN** the focus and the selection go to Coach, Diagnostics, Live, Diagnostics and Live, and each tab stays in the Tab order; the session panel tabs, the scope graph tabs, the preset editor tabs and the target editor tabs use the same keys

#### Scenario: A dialog takes and keeps the focus
- **WHEN** the user opens the New session dialog, the Keyboard shortcuts dialog, the end-of-session summary or the History delete confirmation with the keyboard, presses Tab and Shift+Tab more often than the dialog has controls, and presses Escape (`web/e2e/keyboard.spec.ts`)
- **THEN** the focus goes into the dialog (the session name, the first control, or Cancel of a delete), stays in it, the dialog closes, and the focus goes back to the control that opened it, or to the start of the main content when that control is gone

#### Scenario: A required decision has no Escape
- **WHEN** the Target change dialog of a session shows and the user presses Escape (`web/src/keyboard.test.ts`)
- **THEN** the dialog stays open with the focus in it, because the session waits for the shooter to confirm the new target or to skip

#### Scenario: A confirmation in the page takes the focus
- **WHEN** the user presses Enter on "Delete all sessions" in Settings → Station and then presses Escape (`web/e2e/keyboard.spec.ts`)
- **THEN** the confirmation text field has the focus, Escape closes the confirmation without a delete, and the button has the focus again
