# Start list of the range hub

## Why

The hub opens the sessions of all lanes without a shooter. So the results board shows no name, and the collected sessions of a match do not tell who shot on which lane. The range officer must go to each lane station to select the shooter there. Each station then makes its own shooter, so one person on two lanes is two shooters in the History of the hub.

## What Changes

- The range bar gets a start list: one name field for each selected lane, with the shooters of the hub as suggestions.
- "New session" on the hub opens the session of each lane with its shooter.
- The hub owns the shooter. A lane station gets the id and the name of the shooter, so one person is one shooter on all lanes and in the library of the hub.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `hub`: new requirement FR-HUB-008.

## Impact

`crates/oosst-station/src/hub_range.rs`, `session_shooter.rs` (new), `session_api.rs`, `history/shooters.rs`, `web/src/hub/`, docs/13 §5.4, docs/17 §4.4 and §4.9, the user documentation. The library format does not change. A lane station of an older version refuses a session with a shooter, and its tile shows the reason.
