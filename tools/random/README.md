# Random tests

These tests use the station in ways that no written test has: wrong requests, damaged files, random clicks, and a hub that stops at a random moment. The Nightly runs each kind for 5 minutes with a new seed, on Ubuntu and on Windows (`docs/design/19-testing-and-quality.md` §2.9). Windows does not run the kinds with a browser (`ui`, `ui3`, `hub-ui`).

## Run a test

Node 22.13 or newer, `npm ci --prefix web` and a built station are necessary:

```
npm --prefix web run build && cargo build --release -p oosst-station
node tools/random/run.mjs <kind> [--seed n] [--seconds n]
```

`all` as the kind runs each kind one after the other. The program uses the newest station of `target/release` and `target/debug`; `--station <path>` selects another one. The exit code is 0 without a defect, 1 with a defect and 2 for a wrong command.

| Kind     | What it does                                                                                                                                                 |
| -------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `rest`   | Sends wrong and extreme requests to each route of `docs/design/17-api-and-protocol.md` §4.10, and damaged session files.                                     |
| `ws`     | Sends wrong and extreme messages on the live stream. A second client must get each answer in time. A client waits when 10 of its commands have no answer, because the station answers after the disk has the change. |
| `files`  | Imports session files with one or two extreme numbers, then reads and changes the sessions.                                                                  |
| `hub`    | Runs a hub with 3 lanes: sessions, later changes, deletions and SIGKILL of the lanes and of the hub. At the end the hub must have the sessions of the lanes, also after more changes of sessions that it has. |
| `ui`     | Does random clicks, keys and values in the UI of a station.                                                                                                  |
| `ui3`    | Does the same with 3 browsers on one station. Three more pages only watch: the Live view, the coach view and the History. At the end each of them must show the same as a page that loads again.                                            |
| `hub-ui` | Does random clicks on the page of a hub with 3 lanes.                                                                                                        |
| `devices` | Stops the camera, the microphone or the complete station for a random time, drops sound, and adds sounds of a neighbour, in 3 stations with a simulated shooter. The simulator knows each shot: a shot is missing only during a fault or just after it, no other sound is a shot, and each position is correct. |
| `scenes` | Starts one station after the other with a random scene: target, size in the picture, light, noise, blur, camera mode, shooter, recoil and sound, in 3 lanes. The simulator knows each shot: no shot is missing, no other sound is a shot, and each position is correct. |
| `calibration` | Calibrates a new station with the wizard, for a random camera mount: rotation, mirror, roll, scale and video delay, in 3 lanes. A script moves the simulated gun through all steps and then fires control shots: each step has a result, and each control shot has the correct position. |
| `settings` | Changes random settings to random allowed values during camera sessions, in 3 lanes. Each answer must show the new values, and a new start of the station must keep them. After a reset of all settings, the station must find each shot of the simulated shooter at the correct position. |
| `sessions` | Sends correct commands on the shots of live and of stored sessions, in 3 lanes: without a plan, with the presets, and with a plan that changes the target. SIGKILL comes directly after the answer of a command. After each step, the totals must agree with the shots, the library with the live state, and the History and the Progress page with the session. A recompute, a refused command and a SIGKILL must not change a session. |
| `roles`  | Pairs a viewer and a coach over a LAN address. A viewer must change nothing, and a coach must not change what only the owner can change.                     |

## Defects

Each kind reports these defects:

- an answer with the status 500, or an answer without an error code
- an answer after 3 s (`--limit-ms`), or no answer
- a station that ends, that does not start again, or that does not stop
- a panic or a line with the level `ERROR` in the log of a station
- an error of the page, an error in the console of the browser, or a part of the page that shows an error
- a missed shot, a shot that nobody fired, or a wrong position (`devices`, `scenes`, `calibration`, `settings`)
- a test that reached too little, for example without one correct command

A refusal with an error code is correct, for example 409 for a command that the session state does not allow, 429 for a second PIN in one second, 502 for a lane without an answer and 503 for a camera without a frame.

## Look for the cause

The report shows the seed and the last actions. The folder `target/random/<kind>-<seed>` has the full list of the actions, the logs of the stations and, after a defect, their libraries. The Nightly uploads this folder. The station uses the clock, so the same seed gives nearly the same test. If the defect does not come back, run the seed for a longer time.

A late answer has the busy threads of the station and the load of the computer. Many busy programs can make an answer late without a defect. Then run the seed again on a quiet computer.

Correct the cause in the product and add a normal test for it. Do not make a check of these tests weaker. When an answer is correct, tell the reason in a comment at the check.

## Isolation

Each station has its own library, settings and home folder, and a free port from 18700 to 18799. With `bwrap` on Linux, the complete test runs in a sandbox without a network, a camera or a microphone. Without it, the stations use only simulated devices.
