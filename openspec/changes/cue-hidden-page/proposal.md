## Why
A browser slows the timers of a page in the background. In Chromium, a timer of a hidden page came 436 to 802 ms late. A shooter who has another window in front of OOSST heard "Start" and "Stop" that much too late. The beeps were always exact, because the audio clock starts them.

## What Changes
- An event of the audio clock starts a voice or light cue when it comes before the timer. In the same hidden page, this event came 9 to 18 ms late.
- A visible page works as before: the timer is exact and comes first. A page without sound uses only the timer.

## Impact
Capability: modes (FR-MOD-004, one new scenario). Code: `web/src/signalAudio.ts`, `web/src/cueOutput.ts`. No new setting.
