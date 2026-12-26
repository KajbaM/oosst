## Why
A user closes the lid of the laptop during a session, or selects "Sleep". The station did not see the sleep. On Windows, the session clock continued during the sleep: after one hour of sleep, a timed phase ended at once, and an automatic session was over. On Linux, the clock stopped, and the session ran on as soon as the user opened the lid.

## What Changes
- After a sleep of the computer, a running session is paused (NFR-REL-020). The pause starts at the last session time before the sleep, so the sleep uses no time of the phase.
- The clients show the reason. The user selects "Resume" to continue.
- A preset with `pause_stops_timer` `false` keeps its rule: its timer runs during each pause.

## Impact
Capability: nfr-reliability (new requirement NFR-REL-020). Code: `sleep_clock.rs` (new), `session_actor/mod.rs`, `session_actor/lifecycle.rs`. One more feature of the `windows-sys` crate. No new setting and no change of stored data.
