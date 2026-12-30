# Sessions

## ADDED Requirements

### Requirement: FR-SES-014 One session for each use of the New session dialog
While the station makes a new session, the New session dialog SHALL NOT send a second request. After a refused request, the dialog SHALL keep the values of the user and SHALL let the user try again.

Priority: M (Must) · Milestone: - · Ref: 13 §4

#### Scenario: Double click
- **WHEN** the user clicks "Create session" two times before the station answers (`web/src/NewSessionDialog.test.tsx`)
- **THEN** the station gets one request, and the UI shows no error

#### Scenario: Refused session
- **WHEN** the station refuses the session (`web/src/NewSessionDialog.test.tsx`)
- **THEN** the dialog shows the reason, keeps the session name, and the button works again
