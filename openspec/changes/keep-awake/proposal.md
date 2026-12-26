## Why
A shooter does not use the keyboard or the mouse for a long time. A laptop with its usual power settings then turns the screen off and goes to sleep in the middle of the session. The camera and the microphone stop, and the session loses its shots. OOSST did nothing against this.

## What Changes
- While a session runs, and for 10 minutes after it, the station asks the operating system to keep the computer and its screen awake (NFR-REL-019).
- The 10 minutes also apply to a pause. Without them, a computer whose last key was an hour ago can go to sleep at once.
- The user can still close the lid or select "Sleep".
- With simulated devices, and as a hub, the station does not ask.

## Impact
Capability: nfr-reliability (new requirement NFR-REL-019). Code: `keep_awake.rs` (new), `hub_mode.rs`, `main.rs`, `tray.rs`. `zbus` becomes a direct dependency on Linux; it was in the tree through `ksni`. No new setting. The station sends nothing to the network: the request goes to the desktop on the same computer.
