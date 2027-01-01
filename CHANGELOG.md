# Changelog

All notable changes to OOSST are in this file. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the versions follow [Semantic Versioning](https://semver.org/). `cargo xtask release-check <tag>` refuses a release tag without its section here. A pull request does not edit this file: it adds a fragment in [`changelog.d/`](changelog.d/README.md), and `cargo xtask version` moves the fragments here (NFR-MAIN-011).

## [Unreleased]

## [0.10.0] - 2027-01-01

### Highlights

- **Finds the target in dim light and at high resolution.** The station filters a noisy image, finds a disc with a soft edge, and refuses more false discs. A slow computer uses more than one processor for the camera images, so 1920×1080 at 60 fps works on more computers.
- **Problem report for the camera.** When the station does not find the target, record 10 s of the camera images in the Diagnostics view and download one file. OOSST sends it nowhere.
- **Decimal or integer scores, everywhere.** One switch changes all scores: totals, series, charts, personal bests, the PDF report and the range hub.
- **Share image.** Make an image with the highlights of a session for social media. It can compare your result with the results of a large competition or with a record.
- **Range hub for a competition day.** A start list with names, a ranking, a wall display for a television, a print, a CSV file, and the results of all relays of a day. The hub starts from the start menu.
- **Sighters first.** Free training starts with sighters. A triangle on the target shows that the next shot is a sighter. Switch **Sighters on** off to count your shots.
- **Calibration with the trigger.** A dry shot accepts a step of the calibration wizard, so you do not click while you hold the gun. After a quick zero, OOSST offers to move the zero.
- **The New session dialog remembers** the choices of your last session.
- **Clear charts and numbers in History.** Each axis has a name with its unit, and averages of directions, small values and equal values are correct.
- **More robust.** One bad value does not reset the settings any more. After an internal error, the station starts the affected part again. When OOSST cannot start, the browser shows the reason.

### Before you update

1. End the session before you stop the old version.
2. If you use a hub, update the hub and all lanes at the same time.
3. The library stays the same: the update does not change it, and 0.9.0 can open it again. But 0.9.0 does not know the new settings and can then use its default settings.

After the update:

- Free training starts with sighters. **Progress** has no value for a session with only sighters. To start without sighters, turn off **Start free training with sighters** in Settings.
- Some values in History are different from 0.9.0, because the calculation was wrong: the average of directions, and the hold values of an episode without a shot.
- A script that calls the API must send `Content-Type: application/json`.

### Added

- The diagnostics show how often the sound clock started again (FR-CAP-010, `audio-clock-row`). An increase during a session shows that the computer is too busy and loses sound. This works on each system.
- The diagnostics show how often the sound card lost sound, because the computer was too busy (FR-CAP-010, `audio-overrun-count`). This applies to Linux without a sound server, for example a Raspberry Pi.
- The training calendar shows the names of the months above its weeks (FR-HIST-004).
- Camera images for a problem report (FR-DATA-011, `camera-images`, Diagnostics view): when the station does not find the target, the owner records 10 s of the camera images in the Diagnostics view and downloads one file. The file has no sound, and OOSST sends it nowhere.
- Routes for camera images (FR-DATA-011, `camera-images`): the owner records 10 s of the camera images into one file, downloads it and deletes it (docs/17). `replay` plays the file after `tar -xf`.
- Check of recorded camera images (FR-DATA-012, `check-images`): `oosst-station check-images <dir>` runs the detection on the recorded frames with the settings of the recording, and tells when and why it does not find the target.
- `cargo xtask clean-temp` deletes the folders that old test runs left in the temporary directory. `cargo xtask ci` runs it before the tests.
- The share image can use your own comparison results, for example the championship of your club: import a file in the share dialog (FR-REP-012). A link opens the newest results of the project.
- Export of the shots and of the trace for a spreadsheet with a decimal comma, for example Excel with a Slovenian or German region. Such a spreadsheet can read the position "1.250" as 1250, or put all values in one column.
- Warning for damaged camera frames (FR-CAP-013, `damaged-frames-reason`): when 5 % or more of the camera frames arrive damaged, the Live view shows a banner with the part and with what helps. The Diagnostics view and the log have the reason of the last damaged frame. Before, only the counter "Decode errors" showed them.
- The end summary of a session without shots lists its holds. Before, the hold drill ended with an empty table (FR-SES-004).
- Results of a whole day on the range hub (FR-HUB-011, `hub-day-results`): the ranking can have the sessions of all relays of a day, with one ranking for each event. Optionally, it shows only the best result of each shooter.
- Range hub (FR-HUB-028, `hub-equal-lanes`): the hub tells you when two stations have the same lane number, with the address of each station. Each new station starts with the number 1. A pasted start list no longer puts a name on one of two lanes with the same number: it shows the name as a name without a lane.
- Range hub: the tile of a lane tells when the camera or the microphone of the lane is lost or is not connected (FR-HUB-024, `hub-lane-devices`).
- Start of the range hub without a terminal (FR-HUB-010, `hub-launcher`): the entry **OOSST range hub** in the start menu of Windows and in the application menu of Linux (`.deb`), and `oosst-hub.cmd` in the Windows zip.
- Range hub: with more than 12 lanes, the tiles are smaller, so 20 lanes fit the screen. A line above the range bar lists the lanes that lost their connection, camera or microphone (FR-HUB-025, `hub-many-lanes`).
- The name of a lane on the range hub opens its station in a new tab (FR-HUB-015, `hub-open-lane`).
- Paste a start list from a spreadsheet: the names fill the selected lanes of the range hub (FR-HUB-017, `hub-paste-names`).
- Ranking on the range hub (FR-HUB-009, `hub-ranking`): the view **Results** shows the places of all lanes in large text, for example on a television at the range. Equal totals follow the ISSF rule 6.15.1.
- Print and CSV export of the results on the range hub (FR-HUB-012, `hub-results-export`): the list of the lanes or of a whole day, in the order of the ranking.
- Share image of the ranking on the range hub, for social media (FR-HUB-018, `hub-results-image`).
- Hub: the target of a lane shows the triangle in its corner while the next shot of the lane is a sighter (FR-LIVE-010).
- Start list of the range hub (FR-HUB-008, `hub-start-list`): type the name of the shooter for each lane before **New session**. The results board shows the names, and the History of the hub keeps the sessions of one shooter together, also from different lanes. Update the hub and all lane stations together.
- Name of the shooter on each lane tile of the range hub (FR-HUB-014, `hub-tile-shooter`).
- Time left of the phase on each lane tile of the range hub, with the time window of a series and a pause (FR-HUB-013, `hub-time-left`).
- A page of the range hub that stays open during an update of the hub tells that it has an old version, with the button "Load the page again" (FR-HUB-004, `hub-version-notice`).
- Wall display of the results on the range hub: the ranking in full screen without controls. A long list turns its pages (FR-HUB-016, `hub-wall-display`).
- The shot list marks a shot outside its window with "Outside". The tooltip tells if the shot counts as 0 (FR-SES-005).
- A banner tells when the computer changes the microphone during a session, for example because you connected a headset (FR-CAP-014, `microphone-name`).
- The Sound page names the microphone that the system uses for its default input, for example a headset that you connected during a session (FR-CAP-014, `microphone-name`).
- Noise filter for dim light (FR-DET-016, `noise-filter`): the station filters a noisy image before it searches the target. In a very dark test image, the adaptive threshold found the target in each frame, not in 2 of 24. Settings → Detection → Target search → **Noise filter** has the values Automatic, Off, Light and Strong.
- **Cancel pairing** on the **Network** page ends the pairing at the station, so its PIN and its QR code stop working at once (FR-NET-014). Before, the button **Close** only hid the PIN, which stayed valid for 5 minutes.
- A setting that corrects live shots for recoil: "Correct live shots for recoil" (Settings, Trace, advanced mode). When the muzzle flips before the next camera frame, the shot position then comes from the aim before the shot. The setting is for guns with a large muzzle flip, for example .22 pistols. It is off by default, because it can also hide a trigger jerk (FR-SHOT-016).
- Radius limits of the user for the target search (FR-DET-017, `search-radius-limits`): Settings → Detection → Target search has **Target radius** with the values Automatic and My limits. With My limits, OOSST accepts only discs from **Minimum radius** to **Maximum radius**, also when the calibration is wrong. You can enter the radius in px or in % of the image width. The camera preview shows both limits as circles.
- **Edit details** of a saved session in the History (FR-SES-013, `session-details`): correct the name, the shooter, the notes, the tags and the conditions. The Settings of the range hub show the shooters, so you can correct a name with a typing error.
- The share image can compare a session with a world record or with the qualification of the Olympic Games Paris 2024, for 10 m air pistol, 10 m air rifle, 25 m pistol and 25 m rapid fire pistol. For a competition, a scale shows each score, the average and your place (FR-REP-011).
- **Share image** in History makes an image with the highlights of a session for social media. It shows, for example, a personal best, tens in a row, or the best shot with its trace. You select decimal scores, integer scores or both, the headline and the facts, for example the number of shots. The image stays on your device until you share it (FR-REP-010).
- A banner tells when the computer is too slow for the camera mode, and what helps (FR-CAP-016, `slow-computer-warning`).
- The banner about a computer that is too slow names a camera mode that the computer can process (FR-CAP-016, `slow-computer-warning`).
- On Windows, the text about a USB link that is too slow also names a camera mode that fits (FR-CAP-012).
- When OOSST cannot start, the browser shows a page with the reason and the path of the log file. Before, a start from an icon showed nothing.
- When the library is damaged and a good backup exists, this page has a button that puts the backup in place and starts OOSST again. The damaged library stays as a copy.
- Free training starts with sighters, so your first shots do not count in the result. Switch **Sighters on** off to count your shots. The setting **Start free training with sighters** turns this off (FR-SES-005).
- The target shows a triangle in the top right corner while the next shot is a sighter, and for a sighter in History (FR-LIVE-010).
- The comparison of the share image has the entry "Automatic: the strongest comparison". It selects the competition in which your session leaves the largest share of the athletes behind, or else the record with the highest percent (FR-REP-011).
- After an internal error, the station starts the affected part again and tells it on the page. Before, it could stay open without taking a shot (NFR-REL-021, `task-guard`).
- In the calibration wizard, a dry shot accepts the orientation, the image quality, the scale lock and the roll. You do not have to click while you hold the gun. The scale lock measures the image directly before the trigger (FR-CAL-017).
- After the 5 shots of a quick zero, the Live view shows where the centre of the group is and offers to move the zero. Before, the mode took the shots, and the zero did not change (FR-CAL-018).

### Changed

- The page Calibration has a heading for each part: the wizard, "Scale and zero by hand" and "Orientation by hand" (`calibration-page-order`).
- The empty History tells what it will show.
- Each axis of the History charts and of the scope graphs has a name with its unit, for example "Aiming time (s)". The ticks of an axis have the same number of decimals (FR-REP-006).
- The session info shows a shooting time of one minute or more in minutes and seconds (FR-REP-006).
- Updated dependencies of the station: `rusqlite` 0.44.0 (SQLite 3.55.0), `hyper` 1.13.1, `getrandom` 0.4.4, `rand_chacha` 0.10.1.
- Updated development dependencies of the web client: `eslint` 10.17.0, `globals` 17.15.1, `@playwright/test` 1.66.1.
- Updated 62 Rust packages, among them `zune-jpeg` 0.5.19, `rand` 0.10.5, `clap` 4.6.10, `uuid` 1.30.0, `mdns-sd` 0.23.1 and `zstd` 0.14.6. The decode of an MJPEG camera frame takes 22 % less time (640×480: 0.36 ms, before 0.47 ms).
- Updated dependencies of the web client: `lucide-react` 1.96.0, and the development dependencies `@vitejs/plugin-react` 6.4.0, `prettier` 3.10.3 and `@types/react` 19.3.4.
- Updated Rust packages, among them `tokio` 1.55.1, `thiserror` 2.0.27, `wasm-bindgen` 0.2.131 and `async-trait` 0.1.95, and the development dependencies `vite` 8.4.6 and `typescript-eslint` 8.79.0 of the web client.
- Each view reads its data again after a failed read, for example the notes and the metrics of a session and the lists in Settings. Before, some views showed the error until you opened them again (NFR-USA-010, `each-read-retries`).
- The trace CSV has a new last column `kind`. It separates sighter 1 from match shot 1 (FR-DATA-004, `export-shot-kinds`).
- The preview of a camera image that is wider than the preview needs less processor time (`fast-preview-size`). On a Raspberry Pi 4, the reduction of a 1920×1080 image takes 0.8 ms and not 10 ms.
- The search for a lost target needs less time, because the local threshold takes many pixels together (FR-DET-001, `faster-local-threshold`). The results do not change.
- The hub collects the finished sessions from up to 8 lanes at the same time, so a lane that answers slowly does not hold the others (FR-HUB-007).
- **End** in the range commands of the hub asks before it ends the sessions of the selected lanes: an ended session cannot continue (FR-HUB-005).
- The tiles of the range hub show the black area of the target larger, so you see where the shots are. The results of the lanes leave out a lane without a session, and on a phone the total is always on the screen (FR-HUB-027, `hub-readable`).
- Hub: the totals and the series of the results board follow the switch **Decimal | Integer** (FR-SCO-010).
- The range hub closes the setup of a new session (preset and names) while the selected lanes run a session, so more lanes fit on the screen (FR-HUB-020, `hub-setup-fold`).
- The tray icon of the range hub has its own title and shows how many lanes are online (NFR-INST-002, `hub-tray`).
- The charts of History keep your choices after a reload of the page: the value and the grouping of **Progress**, the chart and its values, the metric of the trend chart, and the tab of the graphs (FR-UI-002).
- The zoom buttons of the time graphs of a shot in History keep the shot at its place. Before, they used the middle of the graph, and the shot went out of view after some clicks (FR-REP-003).
- The readiness checklist names the microphone that OOSST uses, for example "Running: USB microphone" (FR-CAP-014, `microphone-name`).
- Settings → Sound: you can select another microphone while the sound capture runs (FR-CAP-009). Before, the list was gray until a click on **Stop capture**, and no text told this.
- The Settings page of a coach shows only the fields that a coach can change (FR-NET-003, `network-limits`).
- A camera with large frames loses no frames on a computer with a slow processor. The station decodes MJPEG frames on more than one processor when one is too slow, for example 1920×1080 at 60 fps on a Raspberry Pi 4. The **Diagnostics** view shows the number of helper threads.
- The end summary and the report show the name of the phase of each series, for example "Phase 3 (Precision stage), Match series 1" (FR-SES-004, `phase-names-summary`). Before, they showed only the number of the phase.
- The statistics show the name of each phase, for example "Phase 2 (Match)", in the scope list and in the phase table (FR-PAR-007, `phase-names`). Before, they showed only the number.
- Phone: the Live view shows the complete target of a running session without a scroll. The session bar has the main controls in one row, and **More controls** shows the others (FR-UI-007).
- The station needs less processor time while the camera sees no target, for example when the shooter lowers the gun (FR-DET-015, `quiet-search`). At 640×480, the search time on an empty image is about half as long.
- The Live view shows only the newest rejected shot. "Older (n)" opens the other ones. So the dry shots of a preparation phase do not push the shot table off the screen (FR-LIVE-011, `rejected-shots-fold`).
- The requests `POST /api/v1/audio/start` and `PATCH /api/v1/calibration-profiles/{id}` read their body directly into the type of the route (NFR-SEC-003). A body without the JSON content type gets 400 `invalid_args`, as on the other routes.
- Calibration wizard, step **Scale lock**: after an unstable measurement the wizard continues to measure. When you hold the gun still, the warning goes away without a second try (FR-CAL-004).
- The switch between decimal and integer scores is now a clear **Decimal | Integer** control in the Live, Coach and History views, the hub and the settings. All scores follow it: totals, averages, series, best shots, the progress chart, the personal bests and the PDF report. Before, only the last shot and the shot tables changed (FR-SCO-010).
- The search for the target in the full image needs about half of the time when objects are in view (FR-DET-019).
- The New session dialog starts with the choices of your last session: session name, target, mode, shooter and discipline. They stay after a reload of the page and a restart of the station (FR-SES-012).
- The end summary tells when all shots are sighters. Sighters are not a result, so the session has no value in Progress (FR-SES-004).
- The Progress tab tells how many sessions have only sighters. These sessions have no value and no best, because sighters are not a result (FR-HIST-002).
- When another program uses the port of OOSST, the message names the port and tells how to select another port.
- The statistics of the Live view and of the Coach view show each value one time. Before, 14 values of the info panel were also in the tiles (FR-PAR-007).
- The Live view tells in plain words what the next shot needs: **NEXT SHOT: FIRST MOVE THE AIM OFF THE TARGET**, then **READY FOR THE NEXT SHOT** (FR-LIVE-011).
- **Rejected shots** shows the reason as a text, for example **Not aiming**, not as a code (FR-LIVE-011).
- The status icon on Linux uses `ksni` 0.4 and `zbus` 6 (ADR-011). Three crates without a maintainer are not in the program any more (RUSTSEC-2026-0370, RUSTSEC-2026-0371, RUSTSEC-2026-0372).
- Each route with a JSON body refuses a body without the JSON content type with 400 `invalid_args` (NFR-SEC-003). A script that calls the API must send `Content-Type: application/json`.
- An open page without a running session uses less than half of the processor time in the browser, so a tablet needs less battery (FR-NET-005, `ui-idle-cost`).
- After an update of OOSST, a page that is still open shows a banner with the button "Load the page again". Before, a tablet in full screen had no way to load the new version.

### Removed

- The settings `calibration.scale_ema_alpha` and `calibration.reference_px` (FR-SET-001). The first one had no effect, and the second one had no control. OOSST ignores them in a stored settings file and in an imported one, and writes this to the log.

### Fixed

- On Linux, the thread that takes the sound from the microphone has the same raised priority as the camera (NFR-PERF-011, `audio-thread-priority`). Before, a busy computer, for example a Raspberry Pi, could lose sound between the camera frames.
- Graphs (FR-REP-006): the numbers of an axis have the decimals of its step. Before, ticks at 0.25 s and 0.75 s showed as 0.3 and 0.8 in the live graphs, and an axis with a small range showed the same number more than one time in History.
- The charts with bars show the first and the last bar completely. Before, the chart cut them in half (FR-REP-006).
- The bars start at 0, and the bars of scores start at a full ring. Before, the mean scores 9.90 and 9.91 looked very different (FR-REP-006).
- The Probability graph shows the value below the pointer. Before, its scores were in the wrong order for the chart (FR-PAR-005).
- The Back button of the browser, and the back gesture of a tablet, return to the view before and do not leave OOSST (FR-UI-011). A reload in History or Diagnostics shows the same view.
- The training calendar shows the day under the pointer in the date format of the browser, as the personal bests do. Before, it showed `2026-11-02` (FR-HIST-004).
- Equipment profiles that use one camera with different image sizes keep their scale. Before, the station gave no aim and no shots after a switch of the profile (FR-CAL-004).
- After a change of the image size, OOSST tells you that the scale is missing, and the calibration wizard measures it again. Before, the wizard waited without end (FR-CAL-004, FR-CAL-016).
- OOSST tells you to lock the scale again after a change of the black diameter of a custom target (FR-CAL-016).
- **Use this version again** refuses a calibration version of another camera (FR-CAL-015).
- **Next phase** ends the calibration wizard (FR-CAL-007).
- **Lock scale** shows the zero of the target and not 0/0. A zero entry in Settings is refused while the wizard sets the zero (FR-CAL-010).
- The nudge pad and the Coach panel start with the scope and the number of shots of the settings (FR-CAL-014).
- **Use this version again** is available also when another target is selected (FR-CAL-015).
- The Camera page shows the mode in which the station opens a new camera. For a camera without 640×480 it showed the largest size, but the station used a smaller one (FR-CAP-002, `camera-start-mode`).
- Another format or size on the Camera page keeps the frame rate and the size when the camera has them (FR-CAP-002, `camera-start-mode`).
- With a stereo sound input, OOSST does not select a channel without a microphone because of its constant offset or mains hum (FR-CAP-010, `channel-without-hum`).
- Charts (FR-REP-006, FR-COACH-004, `chart-numbers`): the axes and the legends have a decimal point in each browser. Before, a browser with Slovenian or German texts showed `1.000` for one thousand and `9,5` next to the values of the page with a point.
- After a change of the session in History, the charts no longer use the shots of the former session for a moment (NFR-USA-009).
- One click on **Move up** or **Move down** in the layout editor of the Coach view always moves the panel. Before, a click had no visible effect next to the sensor panel, which shows only on a station with sensors (FR-COACH-001).
- The what-if panel shows a gate value that another browser changed, and a refused value shows its problem as a sentence (FR-SHOT-012).
- Coach view: when the camera preview stops, the panel shows the reason and the button "Try again". Before, the user had to hide the panel and show it again, also after a new session (FR-COACH-002).
- The target of the Coach view fills its panel on a phone and on a tablet. Before, an empty band was above and below it (FR-COACH-001, `coach-target-size`).
- Shot table (FR-LIVE-003, `column-menu-footer`): the list of columns ends above the footer. Before, the footer of a wide screen covered the last column, "Release quality", and a click did not reach it.
- Number fields (NFR-USA-011, `comma-in-number-fields`): a decimal comma is correct. Before, Chrome, Edge and Safari with English texts dropped the comma without a message, so `4,5` gave 45. Firefox refused the text.
- History: when you open the session that is selected in "Compare with", the comparison table goes away. Before, the table compared the session with itself (FR-HIST-005).
- The comparison of two sessions shows the units, and each value has the decimals of the session info. Before, it showed "45.00" shots and a shooting time without a unit (FR-HIST-005).
- Composite: when an undo removes the selected series, the panel shows the current series again. Before, the target was empty while the list showed "Current series" (FR-COACH-003).
- The end summary and History do not say "Conforms to ISSF rules" any more (FR-MOD-007, `conformity-claim`). The station checks only pauses and changes of the time, so the line was also there for free training and for a match with extra shots. "Does not conform to ISSF rules" stays, with its reasons.
- The caption of the correlation shows a very small p-value as `p < 0.001`, not as `p = 0.000` (FR-REP-006).
- Texts about one thing have the singular form, for example "Calibrated 1 day ago" and "1 attempt remains". A calibration of today shows "Calibrated today" (NFR-I18N-001).
- The voice commands come at the correct time also when another window is in front of OOSST. Before, they came up to 0.8 s late.
- Preset editor and target editor: a number can have a decimal comma, for example "11,5". The decimal keypad of a phone or tablet has only the separator of its region. A random time "5-10" can now be typed on a phone too (FR-MOD-005, FR-SCO-008).
- Target editor: the form can change a target with an inner ten from the decimal score (FR-SCO-008).
- The delete confirmation in History closes when the view moves to another session. Before, it stayed open and then named the session that another device had started (FR-REP-008).
- On a Linux desktop, the camera, vision and audio threads get a higher priority from the desktop service RealtimeKit. Before, OOSST could lose camera frames while other programs used the processor.
- Detection in very dim light (FR-DET-020, `dim-light-edge`): with a dark camera image, the station did not accept the target, also when the image had little noise. The limits for the edge and for the automatic noise filter now follow the brightness of the image. The trace also has fewer breaks when the noise of the image is near these limits.
- Averages of directions (FR-MET-005, FR-HIST-002, FR-HIST-005): the mean of the shot direction, the release direction and the hold ellipse angle is the mean direction. Before, two shots at 359° and 1° gave 180°, the opposite side. The SD, the trend, the progress chart and the session comparison use the shortest turn. Scores and stored values do not change.
- A direction a little before 12 o'clock shows as 0°. Before, the statistics and the tip of the shot arrow showed 360° (FR-MET-005).
- A correction or a zero change in the 10 s after "Discard session" no longer moves shots of the discarded session. Before, the moved shots got a new score, but the totals of the session kept the old score after "Undo discard" (FR-CAL-011, FR-SES-006).
- The Live view shows no controls that change a shot while the session is discarded.
- Only the main mouse button moves the target. Before, a click with the right button could move the view, and it moved the shot in the shot correction mode (FR-PAR-003, `drag-main-button`).
- A browser that is too old for OOSST shows a text that tells you what to do. Before, the page stayed empty.
- The list of the non-shot episodes counts from 1 without gaps. Before, the first episode had the number 0, and the episodes with a shot made gaps (FR-REP-005).
- The correlation chart and the report say that all values of one axis are equal when this is the reason for no correlation. Before, they asked for at least 5 shots, also with 60 shots (FR-REP-006).
- The series table does not mark the same series as "best" and "worst" (FR-MET-005).
- Two equipment profiles or two shooters with the same name show when they were created. An imported session brings the profile and the shooter of its station, so a library could have some profiles with the name "Default" (FR-PRO-002).
- An error message in the History graphs, the comparison, the Coach notes and the Coach calibration has the colour and the mark of an error (NFR-USA-005).
- The buttons of the latency test do not touch each other (FR-TOOL-005).
- The JSON summary no longer has a series for calibration shots (FR-DATA-004, FR-CAL-010, `export-shot-kinds`).
- The import refuses a session file with an extreme number, for example a shot time near the limit of a 64-bit integer. Before, the session was imported, but its metrics and its trace could not be read (FR-DATA-005, `extreme-numbers`).
- A request for the simulator truth with an extreme time gets the answer 400. Before, the connection closed (FR-SIM-002, `extreme-numbers`).
- A short network failure at the start of the page could leave the Live view without a target until the next session, and the New session dialog without targets or shooters. A range hub could show the page of a lane. Failed reads start again now, and the page shows the error (NFR-USA-010, `first-reads-retry`).
- A lift or a slow movement of the gun no longer gives the warning "The light flickers at … Hz" under a steady light. The false warning came at usual frame rates near 30, 60, 100 and 120 fps (FR-PAR-011).
- Focus check with a high resolution (FR-CAL-003, `focus-limit`): the wizard and the focus bar said that the image is not sharp, although the lens was in focus. The limit now follows the size of the black disc in the image. Up to a diameter of 100 px it is the same as before.
- Search for the target in a large image (FR-DET-015, `full-frame-search`): with 1920×1080 and dim light, the search of the full image was slower than the camera. The station dropped frames and did not find the target again. The search now uses a reduced image first and needs 2 to 6 ms, not up to 65 ms.
- Statistics: a full series of 5 shots, for example in the 25 m presets, does not show as "partial". The running series is not marked as the worst series (FR-SES-007).
- Share image: a shot high or low on the target is always in the picture, a session with series of 5 shots has the fact "best series", and a shot that counts 0 is not a ten (FR-REP-010).
- The session bar does not show "SIGHTERS" and the sighter switch after the end of a free training session (FR-SES-005).
- The graph "Intervals" follows the switch **Decimal | Integer** (FR-SCO-010).
- Calibration wizard: the noise after an accepted trigger is no tap of the next step and no calibration shot (FR-CAL-017).
- The start guide and the quick start tell correctly how to replay a shot: with the play button of its row in the shot table (NFR-USA-007). A click on the row itself does nothing.
- The top bar shows the same shot count as the session bar (FR-UI-007, `header-shot-count`). Before, it also counted the sighters and the excluded shots, so a match of 60 shots could show 66.
- The session bar and the results board of the hub do not show the total of the sighters after the start of the match: they start at 0 (FR-SCO-005, FR-HUB-006).
- The shots of a quick zero do not count in the total of the session bar (FR-CAL-010).
- An edit after an import with **Replace** no longer writes the title, the tags and the totals of the former session over the imported session. The Live view closes the replaced session (FR-DATA-005, `held-session-reload`).
- A rejected sound that you promote after a correction in History becomes a shot at the correct place (FR-CAL-014, `held-session-reload`).
- An edit no longer sets a changed shot delay back (FR-PAR-014, `held-session-reload`).
- High-contrast mode of the operating system, for example the contrast themes of Windows: the selected tab, group and button are visible, legends and bars keep their colours, and the charts follow the palette (FR-UI-012).
- After a recalibration, a new shot delay or "Refresh history", all parts of the History view show the new values, also the overlay traces, the scope graphs and the episodes (FR-REP-001, `history-refresh`).
- History follows a session that another device starts (FR-REP-001, `history-refresh`).
- "Refresh history" also refreshes the Progress tab, and an import from this tab opens the imported session (FR-HIST-002, FR-REP-001, `history-refresh`).
- The scope graphs of a session with a target swap use the correct target. Before, the expected total counted all shots on the first target (FR-PAR-005, `history-refresh`).
- History: "Filter sessions" finds the text that the list shows, for example "air pistol". Each word can be in another part: the name, the notes, the tags, the target, the shooter, the discipline, the session mode or the lane (FR-REP-001).
- The History list showed "custom" and a long number for a session with a custom target. It shows the name of the target now, and the search finds the name (FR-REP-013, `history-target-name`).
- After a crash, a session with series of 5 shots has the correct series and the correct "Best series" in History (FR-SES-007).
- The **Shot delay** control in History shows the delay that the session used. Before, it showed 0 when the delay came from the settings (FR-PAR-014).
- **All traces** works for a session with more than 200 shots (FR-PAR-004).
- The setting **Moving average window** also applies to the trend of the score, in the statistics and in the PDF report (FR-MET-007).
- A recalibration in History works while an excluded shot is selected (FR-CAL-014).
- After an import, the shooter filter of History shows the name of a new shooter (FR-HIST-001).
- The progress chart leaves out the follow-through values of shots with recoil (FR-HIST-004).
- The end summary shows the reasons of rejected sounds in words and not as codes (FR-SES-004).
- The hub no longer shows a session as failed when you deleted it on its lane (FR-HUB-007, `multi-station-hub`).
- A range hub writes each session file that it collects to the disk, not to the memory (FR-HUB-007, `hub-collect-memory`). Before, two large files could fill the memory of a small computer.
- An import and a collection use a folder next to the library, not the temporary folder of the OS, which is in the memory on a Raspberry Pi (NFR-SEC-003). The next start deletes the folder when a power cut stops an import.
- Range hub (FR-UI-009, FR-UI-013, `hub-control-style`): the buttons have the same look as the buttons of a station, and the buttons that end sessions or remove a station have the warning colour. The warning about equal lane numbers breaks a long lane name into lines, so the page does not scroll to the side on a phone.
- The results of a day on the range hub start empty after midnight (FR-HUB-011, `hub-day-after-midnight`). Before, a page that stayed open showed the last sessions of the evening also as results of the new day, until each lane started a new session.
- "Last data at" of a lane without a connection also has the date when the data is not from today (FR-HUB-004).
- Range hub: the tile of a lane that did not answer a command shows "No answer:" and not "Refused:". The hub does not know then if the lane did the command (FR-HUB-023, `hub-lane-answer`).
- When a lane loses its power while the range hub copies its session, the hub gets the results of the other lanes after 15 seconds and not after up to 5 minutes (FR-HUB-022, `hub-lane-gone`).
- A range hub does not wait longer than 5 s for the address of a lane that you added by its host name (FR-HUB-002, `hub-name-time`). Before, a network without a name server could delay the check of all lanes and the answer of "Add station".
- A typing error in the PIN field of a lane on the hub no longer costs one of the 5 attempts at the station: the hub tells you to enter the 6-digit PIN (FR-HUB-003).
- The PIN fields accept a PIN with spaces, for example a pasted `123 456` (FR-NET-003, FR-HUB-003).
- The ranking on the range hub is correct for sessions with more than 20 shots (FR-HUB-009, `hub-ranking-full-list`). Before, the places on the views "Results" and "Wall display" came only from the last 20 shots of each lane, while the totals were correct. This applied to the sessions on the lanes now, also in the CSV file, the print and the share image. In the ranking of a day, only the sessions that still ran had this error.
- A lane without power or network does not lock the commands of the range hub for 5 seconds any more: after 1 second, the range officer can send the next command to the other lanes (FR-HUB-021, `hub-silent-lane`).
- A session with the simulator took a place in the ranking of the range hub. It has its own event now, with the word "simulator" in its name (FR-HUB-026, `hub-simulator-results`).
- A lane with a slow network does not delay the sessions of the other lanes on a range hub (FR-HUB-007, `hub-slow-lane`). Before, the hub waited for all downloads of a round, for up to 20 minutes, before it asked the lanes for new sessions.
- Controls of the range hub are large enough for a finger on a tablet and a phone (FR-HUB-019, `hub-touch`). The same applies to the pairing page and the window of the camera preview.
- The import of a session file works directly after the delete of that session (FR-DATA-005, `import-after-delete`). Before, OOSST told for 10 s that the library had this session with other content.
- Import of a session file: when the station refuses a large file before the upload ends, for example because the disk is full, the browser shows the reason and not a network error (FR-DATA-005).
- Import of a wrong file (NFR-SEC-003, FR-DATA-005, `import-file-checks`): the page tells the reason. In Firefox and Safari, a large file, for example a photo, gave only a connection error. A file that the browser cannot read, for example a file that is only in a cloud, gave no message in Presets and Targets.
- Import of a session file (FR-DATA-005, `import-keeps-heart-rate`): "Replace" keeps the stored heart rate and respiration data when the file has none. Before, it deleted them without a message, because a normal export leaves these data out. An unchanged file of such a session is now "identical".
- Settings: after the import of a settings file, the open settings and the views of this browser show the imported values. Before, they showed the former values until you loaded the page again (FR-SET-011).
- The interval between shots is correct at once after you restore a shot or change its kind. Before, the old value stayed until a recompute (FR-MET-002, `interval-after-edit`).
- The computer with OOSST does not go to sleep and does not turn its screen off during a session, also when nobody uses the keyboard. The same applies for 10 minutes after a pause or the end of the session.
- An open form of the library (shooter, equipment, preset, target) and the text of a coach note stay when you open a different view, press Back or load the page again. Before, all changes were lost (FR-UI-015).
- Equipment profile (NFR-REL-022, `keep-usable-profile`): one value that the station does not accept does not stop the use of the profile. Before, the station started without the camera controls, the shot sounds and the calibrations of the profile, and only the log had a message. Now it uses all other values, and a banner names the refused setting.
- Settings file (NFR-REL-022, `keep-usable-settings`): one value that the station does not accept, for example after the installation of an older version, resets only its own setting. Before, all settings got their default values. The message names each refused setting.
- The ring labels 9 and 10 of the distance lane are not on top of each other, and the labels "Shot" and "Accepted" start at their line (FR-REP-003).
- The lanes of the History shot view have no empty area below the time axis (FR-REP-003).
- On a tablet, a drag with a finger on a lane of the History view selects a time window, and a tap moves the replay (FR-MET-010, `lane-touch`).
- Only the main mouse button moves the replay from a lane (FR-REP-003, `lane-touch`).
- Trace of a camera with a large image (FR-TRK-007, `late-samples`): when the decode of a frame took more than 40 ms, the Live view showed single dots and no trace. A late sample does not break the trace now. The decode of large MJPEG frames is also much faster in a development build.
- Position of a shot on a slow computer or with a large camera image (FR-SHOT-006, `late-shot-samples`): the station could decide a shot before the image after the shot was ready. The shot then had an approximate position or no position. The station now waits up to 500 ms longer when the camera already gave this image.
- The station does not start with a new empty library when the library file is empty, for example after a power cut, and a good backup exists. It shows how to restore the backup. It also keeps the write-ahead log of such a library.
- One damaged entry in the library does not hide the other sessions of History.
- Rapid-fire series: the values of the last shot in Live and Coach, and the cross of the average aim point, use only the trace after the previous shot, as the shot table does (FR-TRK-006).
- Long names on a phone (FR-UI-013, `long-lane-name`): a long lane name in the heading of a History session breaks into lines, so the page does not scroll to the side. The Coach view shows the complete title of the session.
- A long session, shooter or equipment name does not make the Live view, the History or the library wider than the window, and does not cover the buttons of its row (FR-UI-013).
- The session list, the series dots and the calendar of the Progress tab show "1 shot", not "1 shots".
- Live view on a laptop with a low screen, for example 1366×768, or 1920×1080 with 150 % scaling: the complete target and the replay controls are in view. Before, the lower part of the target or the replay controls were cut.
- A phone in landscape shows the complete target.
- A series with one shot for each window, for example in the elimination stage of a 10 m final, does not show as "partial". A sixth shot in a window of five does not make the series partial (FR-SES-007).
- After calibration shots, the series strip, the target, the composite and the PDF report show the correct shots of a series (FR-SES-007).
- A session with match series in more than one phase shows the phase in the name of each series, for example "Phase 3, Match series 1" (FR-SES-007).
- The live 10a0 of a match shot does not use the sighters (FR-MET-002).
- A hold drill does not show "0 shots left", the hub shows "Target change" in the break, and OOSST does not offer an undo without a valid shot (FR-LIVE-005, FR-HUB-004, FR-SES-006).
- The trace compare in History and the trace export use the setting **Follow-through window**. Before, they always used the default (FR-REP-004, FR-DATA-004).
- The mean curves in History do not jump at their ends. They have no value where fewer than half of the shots have a sample (FR-PAR-005, `mean-curve-edges`).
- The metric "Shift best score" shows as a score, for example 10.3. Before, it showed as "103.00 0.1 ring" (FR-MET-009).
- The SD and the range of a metric have the same decimals as its mean (FR-MET-009).
- After a change to a quieter microphone during a session, the station accepts your shots again. Before, it rejected each shot as too quiet until the next session (FR-SHOT-004, `microphone-change-levels`).
- The diagnostics always count the loss of a microphone and its detection time. Before, a loss could be missing when the audio worker ended at the same moment as the device (FR-CAP-008).
- Sound settings: a selected microphone that is not connected shows as "not connected". Before, the list showed "Automatic", and the user could not select "Automatic" (FR-CAP-009).
- History: the scope graphs show when the curves use only the first 200 shots (FR-PAR-005).
- Sight click calculator (FR-TOOL-008, `minus-on-a-phone`): the fields of the group centre open a keyboard with a minus key on an iPhone. Before, a group left of the centre or below it could not be typed there.
- The station refuses an MJPEG camera frame that lost a part of its image data on the way from the camera. Before, it accepted most of these frames, and some of them gave a wrong aim point. Settings → **Camera** counts the refused frames as "Decode errors".
- Each MJPEG camera frame is decoded one time again. A library update made most frames need two decodes, so the decode took two times as long (FR-CAP-004, NFR-PERF-002).
- Lists of names (FR-PRO-001, FR-PRO-002, `names-in-order`): a shooter or an equipment profile with a first letter such as Č, Š or Ž is at its place in the alphabet. Before, it was after Z. The search of History finds "Žiga" also with "ziga".
- Export of a session (FR-DATA-004, `names-in-order`): the letters of each language stay in the file name. Before, "Škofja Loka" gave `_kofja_Loka-shots.csv`.
- The Camera page of Settings does not move sideways on a phone when the device path is long (FR-SET-013, `narrow-settings`).
- A double click on "Create session" sent two requests. The session started, but the user saw the error "End the active session before creating another" (FR-SES-014, `new-session-once`).
- A small negative position, difference or metric that rounds to zero shows as `0.00`, not as `-0.00` (NFR-I18N-002).
- A pull-down on a tablet and a swipe on a touchpad do not reload or leave the page during a session. Before, the start and stop signals were silent after such a reload.
- "Set zero" of the calibration nudge pad marks an empty field (FR-LIVE-007, `nudge-empty-field`). Before, the button did nothing and gave no message.
- Downloads: a file stays available for one minute after the click. Before, the browser could lose the file when it read it later than the click (FR-DATA-004).
- Calibration wizard, step **Orientation**: the lift of the gun and the wobble of the hold are no longer taken as "move right". Before, the wizard could propose a wrong rotation or mirror, mostly with a camera of high resolution. The smallest move now depends on the size of the black disc in the image (FR-CAL-002).
- Shots after a false shot (FR-SHOT-004, `own-shot-levels`): the check "Not much quieter than my shots" now uses what you say about each sound. A shot that you delete no longer sets the level for the next shots, and a rejected sound that you count as a shot does. Before, two loud sounds of a neighbour could make OOSST reject all your quieter shots until the next session, also after you deleted them.
- The browser does not translate the app. Before, a translated page kept old scores and metrics on the screen. You can still translate the user guide.
- The address `/help/` opens the user guide. Before, it opened the app.
- The **Network** page removes the PIN when the station ends the pairing after 5 wrong PINs (FR-NET-014).
- A tablet stays paired with the station and with the range hub when both run on one computer (FR-NET-015, `pairing-cookie-port`). Before, the second pairing stopped the live view of the first one.
- A device that is paired for more than one year (FR-NET-015, `pairing-cookie-renewal`): the live view opens again without a new pairing. Before, the browser deleted the token cookie after one year, the station refused the live stream, and the page tried to connect again for ever without a message.
- Camera controls on a phone (FR-UI-007, `phone-camera-controls`): the slider of each control uses the width of the screen, and the range text is below it. Before, the range text covered the button **Reset**, and the slider was only 40 px wide.
- Readiness checklist on a phone (FR-PRO-003, `phone-readiness`): the complete list is on the screen. Before, in History and the other views with an ended session, the left part of the list with the names of the checks was off the screen.
- The button "Preview on" and the PREVIEW sign no longer stay after the end of a session. The button is also hidden during a pause, because the station refuses the change then (FR-PAR-008, `preview-after-end`).
- The footer of the target print stays on a small sheet: a long line continues on the next line. Before, the end of the line with k, the date and the version was off the paper (FR-TOOL-001).
- The target print on a narrow paper, for example photo paper of 10 × 15 cm, has the complete 100 mm ruler (FR-TOOL-001).
- The sessions with the simulator counted for the personal bests, the progress chart and the training calendar. They do not count now. A check box in the Progress tab includes them. The PDF report of such a session names the simulator (FR-HIST-006, `progress-simulator`).
- A sound after the end of a session no longer changes that session. Before, the station wrote the complete session again for each sound, and the range hub downloaded it again (FR-SHOT-009, `quiet-ended-session`).
- After an update of the software, the stored sessions keep their change time and their control time. Before, the range hub showed a false conflict for each collected session, and metrics with another control time changed (FR-SCO-009, `quiet-recompute`).
- `oosst-station --version`, `--help` and `check-images` print only their result (`quiet-version`). Before, a log line with the storage locations came first.
- A rapid-fire series with the sound preset for cartridge guns does not lose shots any more. In a rapid-fire window, the refractory time is at most 500 ms (FR-TRK-006).
- The series of 25 m rapid fire and of the 10 s and 20 s stages of the standard pistol can be completed: in a short window with shots left, the next shot needs no target exit. **Rapid fire: longest window time for each shot** in Settings changes the limit (default 10 s) or switches the rule off (FR-TRK-006).
- A raw recording keeps the times of the sounds and frames after a loss (FR-DATA-009, `record-raw-holes`). When the audio input lost samples, each later sound was too early, and the dataset was marked as complete. After a restart of the camera or the microphone, the later times were wrong.
- `record-raw` refuses a folder that already has a recording (FR-DATA-009, `record-raw-keeps-data`). Before, a second recording into the same folder replaced the first one without a message.
- When the station refuses a new session, for example because a session runs, the screens no longer show "History write failed; session stopped". Only the client that asked for the session gets the reason (FR-UI-004, `refused-session-message`).
- Coach and viewer devices (FR-NET-003, `remote-unknown-role`): while the page connects to the station, it shows no buttons that the role cannot use. Before, the page showed the buttons of the owner for a moment, and for as long as the live stream could not connect.
- A warning that you hid comes back when its problem goes away and later comes again (FR-UI-004, `repeated-notices`).
- Each station error and each stream gap shows a message, also when the text is the same as before (FR-UI-004, `repeated-notices`).
- A voice, beep or light signal of a former session does not play in the next session, and no signal of the next session is lost (FR-MOD-004, `repeated-notices`).
- The message "Session discarded" counts down in each session (FR-SES-004, `repeated-notices`).
- `oosst-station replay` plays a dataset from its first frame. Before, it skipped the frames of the time that the station needed to start. On a slow computer, the first shot could be missing, and there was no error.
- `oosst-station replay` ends also on a computer with a slow disk, and it does not end before the last shot is stored. When a replay does not end in its time limit, the error tells what is left.
- `replay` does not fail any more on a computer with a slow disk. The camera pipeline of a replay now waits for the session (FR-DATA-009, `replay-waits-for-input`).
- The series tables of the PDF report are readable with many metrics: the columns that do not fit continue in a next part of the table with the shot number (FR-PAR-015).
- A shot far outside the target card does not cover the text of the PDF report any more (FR-PAR-015, `report-outside-shots`). A line below the picture has the number of these shots.
- The shot tables of the PDF report mark a shot outside its time window with `*`, and with `* (0)` when it counts as 0. Before, the scores of the table did not agree with the total of the series, and the report did not tell why (FR-PAR-015).
- A long session title does not push the page number and the version off the page of the PDF report (FR-PAR-015).
- In a browser that blocks site data, a change of a view setting applies until the page loads again. Before, it returned to the default at once (FR-UI-014).
- The pairing page tells when the browser blocks site data, and does not use the PIN or the owner claim (FR-UI-014).
- "Copy diagnostics" works on a device that opens the station over HTTP (FR-UI-014).
- After the owner revokes a device, its browser always shows that the owner revoked the access. Before, it sometimes showed "This device is not paired with the station." (FR-NET-006).
- The roll step of the calibration wizard works with a gun in the hand. Before, it waited for a gun that was completely still, so it never ended (FR-CAL-005).
- You can change the orientation and the roll by hand also during a session. The change applies from now. Before, the station refused it, and the message showed far below the field (FR-CAL-015).
- Search for the target in a room with other round dark objects (FR-DET-018, `round-object-search`): the search could take a lamp or a shadow and not the target. It now prefers the object with the best circle shape and contrast. It also finds the target on a wall that is brighter than the paper.
- Target lost after a change of the light (FR-DET-019, `search-threshold`): the search used the brightness of the last searched area for the next one. After an aim at a bright wall, a target in dim light was found late. It is now found in the first frame.
- Target on a wall that is much brighter than the paper (FR-DET-018): the paper card could hide its own black disc in the search.
- When you install an update and the old version still runs, OOSST tells it and shows how to stop the old version. Before, a click on the icon opened the old version without a word.
- History: a stored filter whose shooter, discipline or mode has no session any more shows in its list. Before, the list showed "All" while the filter hid every session (FR-REP-001, FR-HIST-001).
- Live target: when an undo removes the selected series or shot, the target shows the current series or the newest shot (FR-LIVE-001).
- New session: a shooter that another client archived is not selected any more (FR-SES-001).
- The import refuses a damaged session file and names the damaged part. Before, some damaged files went into the library, and History then showed an error and not the session list.
- A size in a custom target can be 10 000 mm at most. The scoring cannot calculate with a larger size.
- The import of a large session file needs only a few MB of memory (NFR-SEC-003, `session-import-memory`). Before, the station held the complete file in memory, which can stop a small computer such as a Raspberry Pi.
- The lists "Compare with" and "Model" of History showed equal entries for sessions with the same title. Each entry has the start time now (FR-HIST-007, `session-option-labels`).
- The number of rejected shots per reason is complete. Before, a refused manual shot replaced the count of the refused sounds (FR-SHOT-009, `session-records`).
- A match that never started no longer stays in History when you make another session (FR-SES-002, `session-records`).
- After a crash during a pause, the stored pause of the recovered session has an end (FR-SES-002, `session-records`).
- The import of a settings file keeps the A/V offset of the station. Before, it replaced the result of the tap test, for all targets (FR-SET-011).
- An export with equipment profiles does not have the id of the microphone, because the microphone belongs to one computer (FR-SET-011).
- The settings show a change that another browser made, also after the selection of another equipment profile. A text that you did not send yet stays (FR-SET-012).
- The note **Saved to equipment profile** names the current profile when the settings open (FR-PRO-002).
- A new threshold or refractory time on the **Sound** page sets the audio preset to **Custom** (FR-PAR-009).
- A refused shot detection value shows its problem as a sentence (FR-SET-001).
- After the restore of a backup, the settings show the equipment profile of the backup without a reload of the page (FR-SET-012).
- Settings → Calibration shows each calibration version one time, with its values. Before, two lists had the same versions. The profiles show the name of the target, not its id (FR-SET-005).
- Settings → Station shows all sizes in the same units. Before, the library had "MB" and the free space "GiB" (FR-SET-009).
- Settings → Library: the marks "Built-in" and "Read-only" do not have the colour of a warning, and the pixel pitch has an example (FR-SET-007).
- The threshold of **Find target** does not show the word "auto" beside "Automatic" (FR-SET-004).
- A setting that you change in one browser applies to the live view and the History charts of the other browsers within about 10 s. Before, the other browsers used the old value until a reload.
- Settings → Calibration starts with the target of your last session. Before, it went back to the air pistol target each time (FR-SET-014).
- **Calibrate** in the New session dialog opens the calibration of the target that you selected in the dialog.
- After a start of the station, the readiness check uses the target of your last session.
- The share image shows the long name of a competition in two lines. Before, the text became too small to read (FR-REP-011).
- On a weak Wi-Fi signal, the camera preview shows a newer picture (NFR-LAT-002, `short-send-queue`). In a test with 2 Mbit/s, the picture was 2.5 s old and is now 0.8 s old. This applies to stations on Linux, for example a Raspberry Pi.
- The station could reject a real shot with "Need 300 ms of continuous tracking" when the camera gave no frames for a short time before the shot, for example on a busy computer. Missing frames do not reject a shot now; frames without the target still do (FR-SHOT-017, `shot-after-missing-frames`).
- The shot table of the Coach view and of History shows the unit below the name of the column, as the Live view does. Before, the text was joined, for example "S1mm/s" (FR-REP-009, `shot-table-units`).
- The table of the personal bests has no empty row for a session without a result (FR-HIST-003).
- A station that runs with the simulator is ready. It does not ask for a calibration, because the simulated camera has one. The start guide of such a station shows only "Try a demo" (FR-PRO-003, FR-UI-010, `simulator-readiness`).
- A session is paused when the computer goes to sleep, for example when you close the lid. Before, a timed phase could end during the sleep on Windows.
- "Stop capture" directly after a change of the sound threshold keeps the new threshold.
- The range bar of the hub reads the presets again after a failed read. Before, "New session" stayed off until a reload.
- Search for the target with a small camera image (FR-DET-015, `round-object-search`): a camera with 640×480 now also finds the target among other round dark objects.
- Detection with a high resolution (FR-DET-021, `soft-edge`): when the edge of the target was not sharp in the camera image, the station found the target with a low resolution, but not with a high resolution. Now it finds the target with both, and the trace is more exact.
- Linux: OOSST does not listen to the sound of the computer speakers any more when no microphone is connected. It shows that the microphone is lost (FR-CAP-015, `speaker-monitor`).
- Corrected requirements and design documents that did not agree with the code: the owner claim of a headless station (FR-NET-003), the scale mode `auto` (FR-CAL-004) and the metric presets (FR-MET-011).
- `cargo xtask links` checks the links of all documents, not only of the user guide (NFR-USA-007).
- A tile of the statistics shows its second value completely, for example "med 10.05" (FR-PAR-007).
- The hold values of the non-shot episodes come from the steadiest control time of each hold. Before, they came from its end, when the gun goes off the target, so each hold of the hold drill looked unsteady (FR-MET-008).
- Session buttons keep their place (FR-LIVE-006, `steady-session-buttons`): "Undo shot" and "Adjust last shot" show from the start of a session, and are disabled until the first shot. Before, both buttons appeared at the first shot and pushed "Pause session" and "End session" to the side.
- Shot replay (FR-REP-002, `steady-zoom-buttons`): the shot buttons and the zoom buttons stay in their place when a replay starts. Before, the time from the shot appeared in front of them and moved them to the side. The zoom buttons are always on one row; before, a phone showed them on two rows in History.
- The end summary shows all columns of a match with long stage names on a laptop: the names get more lines. Before, the names pushed the last column out of the dialog (FR-SES-004).
- The dialog "Target change" opens with the focus on "Confirm" and not on "Skip" (NFR-USA-003, `swap-dialog-focus`). Before, for a coach, a press of Enter skipped the scale of the new target, and the station could then not score the next shots.
- Preview and Sighters now count at the time of the shot. A sound during the preview no longer becomes a shot when you promote it later, and a promoted shot keeps the kind that applied when you fired it (FR-PAR-008, FR-SES-005, `switches-at-shot-time`).
- **Restore an earlier version** in History no longer moves the shots on the other target of a session with a target change (FR-CAL-014, `target-swap-calibration`).
- An import keeps the calibration history of a session when the library already has a calibration for the same equipment and target (FR-DATA-005, `target-swap-calibration`).
- The lens calculator starts with the image size of the selected camera. Before, it started with 640 × 480 px for each camera (FR-TOOL-004).
- **Use the group of the last session** in the sight adjustment tool also selects the discipline of the session. Before, a group of a 25 m session gave the clicks for the selected discipline (FR-TOOL-008).
- Text fields on a touch screen (FR-UI-007, `touch-field-font`): they have a font of 16 px. Before, Safari on an iPhone zoomed the page at each tap on a field, and the page stayed zoomed.
- The status bar does not show a red tracking value while the gun is down between two shots. It now counts only the frames that the tracker loses while you aim (FR-TRK-005, `tracking-quality-aim`).
- The answer to a refused settings patch names each refused setting and its limit (NFR-SEC-003). Before, a value outside the type of the setting gave only the first problem, without the name of the setting.
- The answer to a refused preset or target names the path of each wrong field, for example `$.phases[0].kind`.
- A zero that you type in Settings during a session is now a zero change of the session. A later **MPI zero** or **Adjust last shot** no longer counts it twice (FR-CAL-011, FR-CAL-012).
- A zero that you type in Settings no longer replaces a nudge that another device makes at the same moment, and the reverse.
- **Undo shot** deletes the last valid shot. Before, it deleted an excluded shot and the exclusion was lost (FR-SES-006, `undo-and-restore-rules`).
- When you restore a deleted shot into a complete match, the last shot gets the mark "out of window", because it is above the shot count of the match (FR-MOD-009, `undo-and-restore-rules`).
- Banners of a viewer (FR-UI-004, `viewer-banner-actions`): the camera and calibration banners have no "Open settings" button when the role has no Settings view. Before, the button had no effect.
- Number fields (NFR-USA-012, `wheel-keeps-value`): the mouse wheel scrolls the page and does not change the value of the selected field. Before, Chrome and Edge changed the value, for example of a detection setting, while the user wanted to scroll.
- Tracking of a wrong object (FR-TRK-008, `wrong-disc-change`): when the gun came up past a lamp or the target of the next lane, the trace stayed on that object. The trace now changes to the target when the shooter aims at it, in about 0.1 to 0.2 s.
- A zero change that the station could not store (for example on a full disk) no longer moves the stored trace later (FR-CAL-014, `zero-change-complete`).
- When two devices change the zero at the same time, both changes count. Before, the shots moved two times and the zero moved one time (FR-CAL-014, `zero-change-complete`).
- **MPI zero** in the Coach view: a second click for the same shots no longer moves the zero a second time. The shots stay in place with the scope "From now", so the first click could look as if it had no effect (FR-CAL-010).
- **Adjust last shot** after a zero change "From now" (nudge arrows, MPI zero or hole detection): the zero change no longer counts twice (FR-CAL-011).

### Security

- Updated the development dependency `semver` to 6.3.2 (GHSA-rfgr-cjwv-66j6: a slow regular expression). The package is not in the installed program.
- Linux: updated `zbus` to 6.12.0 (RUSTSEC-2026-0724, RUSTSEC-2026-0740, RUSTSEC-2026-0752). With the older versions, a wrong message of a different local program could disconnect the station from D-Bus, use up the memory of a D-Bus service or stop its answers. OOSST uses D-Bus for the tray icon, for the request to stay awake and for the priority of the threads.
- Only the owner can change the storage settings, for example the number of backups to keep. Before, a paired coach could also change them (FR-NET-003, `network-limits`).
- The station reads at most 4 KB of a pairing request, and one client can have at most 64 stream channels (NFR-SEC-003, `network-limits`).
- A lane can no longer sign a browser out of the range hub (FR-HUB-004, `network-limits`).

## [0.9.0] - 2026-12-25

### Highlights

- **Try OOSST with one click.** A new station shows **Try a demo** with a simulated shooter, and **Set up my camera** with one next step at a time.
- **Easier calibration.** The wizard checks your camera, finds the target, teaches your shots, and tells you when the station is ready. The focus bar and a large camera preview help you to focus the lens.
- **More robust tracking.** The new defaults keep the target in more situations. The black disc can be as large as you like: there is no maximum size any more.
- **Range hub.** One screen for all lanes: start a match on all lanes, follow the results and collect the sessions.
- **Raspberry Pi image.** Write one image to a microSD card and use OOSST from your phone or tablet. The image is new: we tested it only in a virtual machine.
- **New tools.** Compare lenses, use a printed target of any size, and calculate the clicks of your sights.
- **Your sessions are safer** on a full disk, after a power cut and with a damaged library. A new command restores the newest good backup.
- **Faster and lighter.** Live, Coach, History and the first page load need much less processor time and data.
- **Experimental, off by default:** OOSST can find the holes of live shots in the camera image and correct the zero. We did not test it with a real gun yet.

### Before you update

1. End the session before you stop the old version.
2. Make sure that the disk has free space for one more copy of the library. The first start copies the library to `backups/pre-migration-v12.db` and then changes the library. On a Raspberry Pi with a large library, this can take more than 30 s.
3. There is no way back with the new library: OOSST 0.8.6 cannot open it, and it cannot open new session files. The copy has your sessions from before the update.
4. If you use a hub, update the hub and all lanes at the same time.
5. Do the A/V tap test again after the update: Settings → **Calibration**. The time of the sound is more exact now.

After the update:

- A setting that you did not change gets the new default. Your own values stay.
- A new session starts with the input source **Camera**. For the simulator, select **Simulator** in the New session dialog.
- A changed metric setting applies to the next session, not to the open session.

The install pages of the user guide have the steps of an update for each system.

### Added

- **Range hub:** the hub (`oosst-station --hub`) now has its own page for all lanes of a range. The new page "Run a range with the hub" of the user guide tells how to use it (`docs/user/use/range-hub.md`).
- Range hub: pair the hub with each lane by the PIN that the lane shows. A restart of the hub needs no new PIN (FR-HUB-003).
- Range hub: each lane has a tile with the live target, the last score, the phase and the connection. A tile also shows a lost connection, a clock that differs by 5 minutes or more, and a station id that two stations have (FR-HUB-002, FR-HUB-004).
- Range hub: send New session, Start, Next phase, Pause, Resume or End to the selected lanes at the same time. The bar shows how many lanes did the command, and each other lane shows its reason (FR-HUB-005).
- Range hub: the results board shows the shots, the total and the series of each lane within 1 s of a shot (FR-HUB-006).
- Range hub: the hub copies each finished session of the paired lanes into its own History. The lane keeps its session (FR-HUB-007).
- Range hub: the hub has a Settings page for LAN access, and you can remove a station from the list (FR-HUB-002, FR-NET-003).
- Live-fire A/V drift monitor (FR-SHOT-014, `av-drift-monitor`): when the recoil of the last 10 live shots does not start with the shot sound, the session summary shows the measured time and asks for a new tap test.
- Calibration (FR-CAL-015, `calibration-restore`): each earlier version in the version history has the button "Use this version again". It stores the values of that version as a new version.
- `oosst-station restore-library` (NFR-REL-010, `damaged-library-restore`): the command replaces a damaged library with its newest good backup and keeps the damaged library.
- You can delete a backup in Settings → **Station** → **Data**. The page also shows the free space of the disk (FR-SET-009, `delete-backup`).
- Focus bar below the camera preview and in the image-quality step of the wizard (FR-CAL-003): turn the focus ring until the bar has its highest value. A mark shows the best value.
- Live-fire hole detection (FR-CAL-013, `m10-hole-detection`): the station finds the new hole of each live shot in the camera image and corrects the zero for the next shots. The Live view shows each result, each change of the zero and why a hole was not used. A result does not go to another session, and a change of the zero between a shot and its result does not count twice. It is off by default (Settings → Calibration, advanced mode). It is not tested with a real gun yet.
- Settings → **Detection**: the table of the detectors shows the live centre, radius and confidence of each detector, next to its time per run (FR-DET-014).
- Three read routes for other programs (FR-NET-008, `planned-routes`): a range of live samples (`GET /api/v1/live/aim`), a range of stored samples (`GET /api/v1/sessions/{id}/aim`) and the statistics of a session, a series or a phase (`GET /api/v1/sessions/{id}/stats`).
- Large camera preview (FR-SET-013): the buttons **Full screen** and **Open in its own window**, and the page `/preview` for a paired phone next to the gun.
- Settings → **Library**: you can delete a shooter or an equipment profile that you do not use. A shooter with sessions stays; archive it instead. An equipment profile with sessions or calibration versions also stays (FR-PRO-001, FR-PRO-002).
- Settings → **Detection**: a graph of the disc radius of the last 10 s, with its median and spread. A stable radius shows that the detection is correct (FR-DET-014).
- Lane of a Raspberry Pi station before its first start (NFR-INST-010, `raspberry-pi-station`): the first start of the service reads the lane number and the lane name from `oosst-firstboot.toml` on the boot partition (`oosst-station --headless --firstboot <FILE.toml>`). A file with an error does not stop the station, and the diagnostics show the result in `station.first_boot`.
- Raspberry Pi image (NFR-INST-010, `raspberry-pi-station`): a release has `oosst-<version>-rpi-arm64.img.xz` for a Raspberry Pi 4 or 5 without a screen, with its checksum and a list file for Raspberry Pi Imager 2.0.11 or newer. Imager sets the host name, the Wi-Fi network and SSH. The image has no password and no SSH key, and OOSST starts as a service.
- **Compare lenses** in the lens calculator: a table of the usual focal lengths with the size of the black area, the field of view and the room for the aim. The table marks the first choice for your camera and discipline (FR-TOOL-006, `shooter-calculators`).
- **I have a printed target** in the reduced-distance calculator: enter the measured black diameter and get the practice distance (FR-TOOL-007, `shooter-calculators`).
- **Sight adjustment**, a new tool: how many clicks move your group to the centre (FR-TOOL-008, `shooter-calculators`).
- A start guide on the Live view of a new station. **Try a demo** starts a session with a simulated shooter with one click and tells what you see. **Set up my camera** shows the steps camera, microphone and calibration, and one button for the next step (FR-UI-010, `start-guide`).
- A banner tells you when the clock of the station and the clock of your device differ by 5 minutes or more. New sessions could get a wrong date without a warning, for example on a Raspberry Pi without internet (FR-UI-004, `station-clock`).
- OOSST writes its log to files in the folder `logs` beside the library, 25 MB at most. When OOSST does not start, the last lines of `oosst.log` show the reason (FR-DATA-010, `station-log-file`).
- The diagnostics bundle has the last lines of the log (FR-DATA-008).
- The target shows the inner ten as a dashed ring, and the value of each ring as a number. **Display options** has a switch for each (FR-LIVE-001, `target-face-details`).
- Calibration wizard (FR-CAL-007, `wizard-device-check`): the wizard checks the camera first: the frame rate and the flicker of the light must pass, and automatic exposure gives advice.
- Calibration wizard: an optional last step to teach the live and the dry shot, and a summary of the changed calibration values.
- After the scale lock, the calibration wizard says that the station is ready and that the next steps are optional, with a button to the Live view (FR-CAL-007, `wizard-ready-note`).
- Warning for a high camera frame rate (FR-CAP-012): when the camera delivers more than `200 - ui.footer.fps_warn_pct` % (default 105 %) of the frame rate of the mode, the camera did not apply the mode. The UI shows the banner "Camera delivers 120.0 fps, more than the requested 60 fps…" with the advice to select the mode again, the readiness item of the camera is `warn`, and the Camera page shows "above the requested rate". The camera performance has `rate.high`, and the camera item of `GET /api/v1/readiness` has `rate_high`.
- **Preparation for external sensors** (heart rate, respiration, movement of the gun and trigger force). This version has only simulated sensors for a simulator scenario: you cannot connect a real sensor yet. The settings, Live, Coach, History and the session files are ready for sensor values. All of it is off by default (FR-SEN-001 to FR-SEN-010, `sensor-streams`).

### Changed

- One device can open at most 8 camera previews at the same time, and all devices in the network together 24 (FR-COACH-002, NFR-REL-016).
- A camera session stores each processed frame with its raw detection and its reject flags, not only the samples of the traces (FR-DATA-003, A9).
- API errors (NFR-SEC-003, `api-input-validation`): each 400 answer has a JSON error body with a code, also for a body that is not JSON and for a wrong path or query value. The web client shows the message of the error, not its JSON text.
- The level meter of the Sound page has 20 updates each second (FR-SHOT-013, `audio-level-20hz`). Before, it had about 6.
- A new session starts with the input source **Camera**. The dialog shows the input source, the target, the mode and the name first; the other fields are in **More details**. When the camera, the microphone or the calibration is missing, the New session dialog says it and opens the correct settings (FR-SES-001, `camera-first`).
- The Camera page shows a repeated camera name, resolution or frame rate one time, and the camera id only when two cameras have the same name (FR-CAP-001, FR-CAP-002, `camera-list-names`).
- The station writes the camera settings file only when a value changed. This saves writes on an SD card (NFR-REL-009, `camera-settings-saves`).
- The borders of the inputs and selects are stronger in the dark and the light theme, so that you can see each field (contrast 3:1, NFR-USA-004).
- The session list and the progress page of History open faster when the library has many sessions (NFR-PERF-013, `history-large-library`).
- The library and the session files (`.oosst`) have the new schema version 14 (NFR-REL-002, NFR-PERF-013, ADR-024, `session-shots-from-rows`, `history-large-library`). Each shot is stored once, so a save of a session with 900 shots writes 186 KB instead of 1.3 MB. OOSST 0.8.6 and older cannot open the new library or a new session file.
- History opens a session with fewer requests: the station computes the metrics of the shots once, not two times (FR-REP-001, `history-loads`).
- A refresh, a correction or an excluded shot in History keeps the session on the page until the new values arrive.
- History reads the metrics, the traces and the episodes of a long session faster, and a recompute needs less time. For a session with 1000 shots in 2 hours, the metrics of all shots need about 0.3 s. Before, they needed more than 2 s. All values stay the same (NFR-PERF-017, `history-sample-range`).
- OOSST uses about a third of the processor time while no session runs (Raspberry Pi 4: 5 % of a core before, 1.7 % now). It checks for work less often, and on Linux it lists the audio inputs only when the sound cards change or each 5 s (FR-CAP-009, `idle-cost`).
- A live session uses less processor time (NFR-PERF-003, `live-loop-cost`): the input loop reads only new samples, and the audio clock does not sort its window again for each period. The results are the same.
- A long hold does not make the Live view and the Coach view slow. After 15 s of aiming, one frame of the trace takes about 1 ms instead of 13 ms in the core. The two views use about a quarter to a third less processor time (NFR-PERF-015, `live-trace-cost`).
- The averages leave out the follow-through values of live-fire shots with recoil. History shows a note for such a shot (FR-MET-001, FR-MET-005).
- The metric "Distance to centre" has the name "DA distance", because the DA setting can select another distance (FR-MET-009).
- The Live view computes the metrics of a long aiming time about 10 times faster, and the statistics of a session with many shots need about a third of the time or less. All values stay the same (NFR-PERF-014, `metric-windows`).
- On a phone, the target of the Live view comes before its display controls, and "Try a demo" shows the target at once (FR-UI-007, FR-UI-010, `phone-target-first`).
- The camera preview stays in view while you change a setting in the groups Camera, Detection and Calibration (FR-SET-013): at the right on a wide screen, at the top on a small screen. A change of the capture mode does not stop it.
- Dialogs (FR-UI-007): the actions of a long dialog, for example "Create session", stay in view.
- Check boxes (FR-UI-009): each check box has the same colour.
- A replay in History needs much less time of the browser. With a session of 1241 shots it now runs at 60 frames per second and not at 19 (NFR-PERF-015, `replay-frame-cost`).
- Detection defaults for robust tracking (FR-DET-001, FR-DET-002, FR-DET-008, `robust-detection`): maximum radius 45 % of the image width, minimum edge gradient 4, radius tolerance 20 % and jump tolerance 3 %. A value that you changed stays; "Reset to defaults" gives the new values.
- The black disc has no maximum size any more (NFR-ACC-003, FR-TOOL-004): the scale lock, the calibration wizard and the lens calculator warn only about a disc that is too small.
- The simple mode of Settings shows no tab for a group without visible content (FR-UI-008).
- The Live view and the Coach view use about half of the processor time in the browser, and a replay uses about a third less. This helps tablets and old laptops most (NFR-PERF-005, `schema-once`).
- Only the owner can read or export stored heart rate and respiration data (FR-SEN-040).
- After an update, a station uses the new default of each setting that you did not change (FR-SET-001, FR-SET-011, `settings-new-defaults`). The settings file and the settings export have only the changed values. From a file of 0.8.6 or older, the four former detection defaults go once.
- The A/V tap test uses the start of the image shake, not the time when the shake passes the noise threshold. The offset is about 0.8 ms smaller and does not depend on the noise of the aim (FR-CAL-006).
- The ring lines in the black are light, and the 25 m rapid fire target shows its white aiming lines (FR-LIVE-001, `target-face-details`).
- The web UI loads faster over Wi-Fi: the first load moves about 0.8 MB instead of 2.7 MB, and a reload moves almost nothing (NFR-PERF-012, `ui-load-cost`).
- The target detection uses less processor time (NFR-PERF-002, `vision-cost`). On a Raspberry Pi 4, a search in the full frame takes 2.3 ms instead of 7.9 ms, so the station loses no frame at 100 fps when the shooter aims again. The results are the same.
- The calibration wizard is the first section of Settings → Calibration. While it runs, the page shows one camera preview and no manual tools, and the banner "Calibration missing" does not show in Settings. The end of the wizard has a button to the Live view (FR-CAL-007, FR-UI-004, `wizard-first`).
- The station refuses a zero change before the zeroing step of the calibration wizard ends, and tells you to finish or stop the wizard (FR-CAL-010).
- Start of the real-time threads (NFR-PERF-011, `thread-start-priority`): on Windows the camera, vision and audio threads have their raised priority from their start. Before, a new thread waited at the normal priority for its first time slice, so a camera open under full CPU load lost frames.
- Pipeline drops over a reconnect (A10, NFR-REL-002, NFR-PERF-001, `drop-count-restart`): `camera.performance.pipeline_drops_since_station_start` counts the drops of all starts of the camera pipeline. The soak checks it, so the drops before the reconnect of the scenario at 120 s are no longer hidden.
- Aim latency (NFR-LAT-001, `aim-wake`): the vision thread wakes the input loop for each frame, so a camera sample does not wait up to 5 ms for the next input tick. The wait of a sample between vision and session actor is 0.3 ms (p95) instead of 1.7 to 5.1 ms.
- Priority of the real-time threads (NFR-PERF-011, FR-CAP-003, `thread-priority`): the camera, vision and audio threads run before the normal threads of the computer, so a virus scan or an update does not cause lost frames on Windows. The frame queue holds all buffers of the driver plus two frames. The diagnostics show `max_queue_wait_us` and `vision_priority_raised`. The Linux service gets the right for `SCHED_FIFO`. The simulated camera renders the frames of its frame loop before its first frame, so a load test does not skip frames.
- Shot decisions during a slow History commit (NFR-LAT-001, `history-write-outbox`): the input loop does not wait for the answer of a shot, so the camera samples continue across a shot. The soak lines show the lost camera samples and the write outbox.
- Write outbox of the session actor (NFR-LAT-001, NFR-REL-001, FR-DATA-002, ADR-025, `history-write-outbox`): a slow History commit does not stop the camera samples. During a commit, only aim messages go to the clients. All other messages and the command answers wait for the commit that contains them. `GET /api/v1/diagnostics` shows `session.history_outbox`.

### Fixed

- The aiming time of a live shot counts the whole stay on the target. Before, the live value and the stored value stopped at 5.5 s, and only a read in History gave the correct value. The station corrects the stored values of earlier sessions after the update, while no session runs (FR-MET-001, `aiming-time-whole-run`).
- The time of a sound is correct on audio systems that give two or more periods at once (FR-CAP-010).
- The A/V offset in Settings → Sound applies to the shots, and an accepted A/V tap test applies to all targets, not only to the target of the test. Settings shows the result of the tap test (FR-SHOT-007, FR-CAL-006).
- Automatic backups (FR-DATA-006, `backup-loop`): with a wrong clock of the computer, or with "Automatic backups to keep" at 0, the station wrote a full copy of the library each minute and deleted it at once. Now the backup of the day stays, and with 0 the station writes none.
- When the disk has no room for the copy that an update makes, OOSST deletes the oldest automatic backups first. Before, OOSST did not start, and on a Raspberry Pi without a screen there was no way out (NFR-INST-004, `backup-room`).
- OOSST also starts on a completely full disk: it deletes the oldest automatic backups and keeps the newest one (NFR-REL-014).
- The copy that an update makes is in the list of the backups, so you can restore or delete it.
- A restore of an older backup does not replace the copy that an update made.
- The calibration wizard shows "No value" and not "Fail" for the motion blur when the camera does not report its exposure time (FR-CAL-003, `blur-no-value`).
- On a Raspberry Pi, the camera list has only cameras. Before, it also had the image and video processors of the board, and a user could select one of them (FR-CAP-001, `board-video-nodes`).
- Settings → Calibration (FR-CAL-002, `calibration-loads`): the orientation and roll fields wait for the stored values. Before, a very fast change could replace the other stored values with defaults.
- Calibration wizard: an old state of the wizard does not come back for a moment after you select a button.
- Detection page: the confidence warning does not mix the counters of two cameras after you select another camera.
- Sound page: the error of one failed read goes away when the next read works.
- Target change dialog: an error does not flash while the station does not answer.
- Station (NFR-REL-008): a camera that answers slowly does not stop the live streams and the other requests. Before, some open camera requests stopped the whole station until the camera answered.
- Camera (FR-CAP-007): the station stores a control change and a scale lock also when the page closes before the camera answers.
- A change of the camera uses the calibration of that camera at once. Before, the station used the scale, the roll and the A/V offset of the former camera (FR-CAL-015).
- A start of the station after a change of the equipment profile keeps the zero and the scale of that profile (FR-CAL-015).
- Camera page (FR-CAP-001, `camera-loads`): the error of one failed read goes away when the next read works. Before, it stayed until you selected another camera.
- Camera page: an edited zero offset stays in its field when the page reads the stored values again.
- A camera that does not have its saved mode at another USB port keeps the saved mode. The readiness list shows the mode in use (FR-CAP-002).
- A change of the camera mode applies to a camera that runs (FR-CAP-002). Before, the camera kept its former mode while a preview or a session was open, or the change failed.
- Change of the camera (FR-CAP-002, FR-PRO-002, `camera-mode-per-device`): the equipment profile no longer keeps the mode and the controls of the former camera. Before, the new camera could fail to open with "Invalid argument (os error 22)". A mode or control change on another camera no longer changes the profile.
- A camera that opens slowly does not delay the shot decisions and the sound of the session (FR-CAP-008).
- The start of a camera session no longer shows the banner "Camera lost: no frames" while the station still opens the camera (FR-CAP-008, `camera-opening-banner`).
- Camera page (FR-CAP-001, FR-CAL-004): the targets and the stored scale show at once, also when the camera needs some seconds, and a scale lock in that time stays on the page.
- The Camera page does not replace the saved camera while it is unplugged (FR-CAP-001).
- The zero fields show the new zero after the calibration wizard and after the restore of a version (FR-CAL-015).
- The top bar shows "Not ready" when the selected camera is not connected, also before a session starts. Before, it showed "Ready" (NFR-USA-005, `camera-readiness`).
- A camera control value, a mode or a selected camera that the station could not save is no longer in use after the error (FR-CAP-007, `camera-save-first`).
- A zero change is stored for the camera also when the tablet or the browser disconnects before the answer. Before, the next session could start with the former zero (NFR-REL-008, `camera-settings-saves`).
- The target and the charts come back when the browser loses its pictures, for example after a sleep of the laptop. Before, they stayed empty (NFR-REL-018, `canvas-restore`).
- The trend chart of the session statistics gets the colours of the new theme at once (FR-UI-006, `canvas-restore`).
- After an internal error of the camera pipeline, the station opens the camera again. Before, it needed a new start (FR-CAP-008).
- The station stores the sample of the last camera frame of a capture (FR-DET-009).
- Camera controls (FR-CAP-007, `capture-gaps`): on Linux, a stored control value that the camera does not keep after a restart now shows an error at the control. Before, only the Windows station did this.
- The nudge pad shows the correct zero, and a taught shot can be deleted, on a paired tablet (FR-NET-003).
- After a target swap, the Live view and the Coach view show each shot only on its own target face (FR-MOD-008).
- The Coach view clears the selected shot when a new session starts (FR-COACH-007).
- The signal choice (play, visual only, mute) also applies when the page opens at the Coach view (FR-MOD-004).
- The Compare panel does not count deleted shots, excluded shots and sighters (FR-HIST-005).
- The station now ends the connection of a tablet that left the Wi-Fi after 60 seconds. Before, the client list could show it for 15 minutes (NFR-REL-016, `connection-limits`).
- A client that reads the camera controls or the device list no longer writes the stored values to the camera during a capture (FR-CAP-007, `control-reads`).
- The correlation chart shows no correlation when a metric has the same value for each shot. Before, a rounding error could give a perfect correlation (FR-MET-006, `core-edge-values`).
- A very large extension of the time (`timer.extend`) is refused. Before, it ended the phase at once (FR-MOD-007, `core-edge-values`).
- A last-shot correction that moves the zero by more than the permitted ±500 mm is refused. Before, the station stored it and then refused each manual change of the zero (FR-CAL-011, `core-edge-values`).
- A shot correction does not move an earlier promoted shot, and each shot of a session with a promoted shot can be corrected in History (FR-CAL-014).
- A correction also moves the deleted and the excluded shots and the rejected sounds in its scope. Before, a shot that the user restored, included or promoted after a correction had the old place and score (FR-CAL-011).
- "Adjust last shot" corrects the shot that the user sees. An excluded last shot or a new shot does not lead to a correction of another shot (FR-CAL-011).
- A damaged camera frame is counted and not tracked. Before, a frame with lost data could give a wrong disc without an error (FR-CAP-004).
- The message for a library that does not open names the file, the reason and what to do. Before, it was only "file is not a database".
- The commands `replay` and `record-raw --simulate` do not write to the library of the user any more. They use the default settings and a temporary library (FR-DATA-009).
- The New session dialog starts with the preset of the setting "Default session preset", and the setting can be a custom preset (FR-SES-001).
- A constant noise that starts during a session, for example a fan, does not stop the shot detection any more (FR-SHOT-001).
- A change of the high-pass frequency does not make a false sound event (FR-SHOT-001).
- Calibration (FR-CAL-004): the page shows the scale lock of a saved camera that is not connected.
- Devices (FR-EXT-006): the card of an absent device shows the message one time.
- After an internal error of the microphone code, the station shows "Microphone lost" and opens the microphone again. Before, it found no more shots and showed nothing (FR-CAP-008, `device-faults`).
- After the selection of another camera, the camera state belongs to the new camera (FR-CAP-008, `device-faults`).
- "Find target" and "Lock scale" work with a camera that gives only a few pictures per second in weak light (FR-CAL-004, `device-faults`).
- A camera opens also when the station cannot read or set one of its controls. The log shows the reason (FR-CAP-007, `device-faults`).
- When the system cannot list the cameras, the Camera page shows the reason and not an empty list (FR-CAP-001, `device-faults`).
- The wizard and the list of sources show the camera mode that runs, also when the saved mode is not available (FR-CAP-002, `device-faults`).
- A disabled button, input or select looks different from a control that you can use (FR-UI-009).
- Full disk (NFR-REL-011, `disk-full-recovery`): the station tries a failed write once per second. Before, it tried about 200 times per second and sent each error to all clients.
- The banner "Storage error" goes away after the next good write. Before, it stayed until a restart.
- When the disk is almost full, OOSST pauses the session while it still has room to save it. You can end the session, delete sessions and change settings. Before, a full disk stopped all of these, and on a Raspberry Pi without a screen there was no way out (NFR-REL-014, `disk-room`).
- The readiness list counts the space of deleted sessions as free, because OOSST uses it again (FR-PRO-003).
- An open Live or Coach view shows the new face of an edited custom target in the next session (FR-LIVE-001).
- Live and History (FR-PAR-001, FR-REP-002, `effect-rule-on`): a new aiming episode does not show the replay position of the former episode for a moment. Another target starts in the centre at once. In History, the replay continues when you press Next shot again before the trace of the next shot is loaded.
- Coach (FR-COACH-005, `effect-rule`): the notes, the shot drawer and the what-if result of the former session or shot do not show for a moment after a change. A late error of the former shot does not show in the drawer of the next shot.
- A correction, the metrics, the shot markers and the report use the projectile diameter of the session. Before, they used the default diameter of the target. For example, a correction in a centre-fire session gave scores that were too low (FR-SCO-006).
- After a target change in a match, a correction scores each shot on its own target face (FR-SCO-009).
- A change of the equipment profile and a settings change at the same time do not leave old settings in use (FR-PRO-002).
- The export of a session file (`.oosst`) works also when the disk of the station is full (FR-DATA-004, `export-full-disk`).
- The SVG, PNG and PDF exports and the History target draw each shot on its own target face after a target swap (FR-DATA-004, FR-MOD-008).
- The shots CSV, the JSON summary and the PDF report wait for the shot metrics; they had empty metric values when you exported too early (FR-DATA-004).
- A change now finishes when the browser closes the connection before the answer. Before, the station could store a new setting and continue with the old one, and the owner claim of a headless station could stay blocked until a restart (NFR-REL-015, `finish-changes`).
- Sound page: a change stays when an older answer of the station comes late (FR-SHOT-013). Before, the page could show the old threshold for one second, and "Start capture" then stored the old value.
- A preview that opens during a change of the camera mode does not take the camera from the running session (NFR-PERF-011). Before, the camera of the session could run without its raised priority.
- The sharpness value also works far out of focus and with the spike filter off, and it ends after a lost target (FR-CAL-003).
- No camera sample is lost when the camera driver repeats a frame number or starts its count again. The camera performance document counts these frames in `driver_sequence_anomalies` (FR-CAP-003).
- The controls of the charts in History have the same look as all other controls (FR-UI-009, `history-coach-details`).
- A shot that a delay change skipped has the correct time after the next delay change, and History shows the number of skipped shots (FR-PAR-014).
- A miss outside its series window still counts 0 after a correction in History, when the phase has the `zero` policy (FR-DATA-007).
- The metrics of the other shots are correct after you exclude a shot or change its kind in History (FR-SES-005).
- The deletion of a session no longer reads the data of all other sessions (NFR-PERF-013, `history-large-library`).
- The text filter of the session list finds the characters `%` and `_` exactly (FR-NET-008, `history-large-library`).
- History shows an error when the episodes, the overlay traces, the scope graphs or the model session do not load. Before, the episode list said that the session has no episodes (NFR-USA-005, `history-loads`).
- The error of one shot or of a failed refresh goes away after the next good read.
- **History**: Replay shot shows the shot again when the replay of the same shot stands before the shot (FR-REP-002).
- "Shot group", "Previous shot" and "Next shot" close an episode replay (FR-REP-005).
- An imported session opens with its own last shot (FR-DATA-005).
- History continues to update a running session after a failed read (FR-REP-001).
- The timeline lanes use the target face of the shot after a target change (FR-REP-003).
- History keeps the correct scores of a session with a target change. A recompute or a correction used the first target for all shots (FR-SCO-009).
- The export of a camera session with a target change to an `.oosst` file works (FR-DATA-005).
- The session list, the personal bests and the PDF report do not count sighters. A shot that counts as 0 has the value 0 in these totals (FR-SCO-005, FR-HIST-003).
- The series of the History totals are the series of the session (FR-SCO-005).
- History and Progress show all sessions, not only the newest 500. Progress shows a load error (FR-HIST-002).
- The target SVG and the JSON summary leave out excluded shots (FR-DATA-004).
- Many corrections of one session stay fast. Before, each correction for the complete session doubled the number of stored calibration versions, and after about 14 corrections the next one needed some seconds (FR-CAL-011, FR-CAL-014, `history-versions-in-force`).
- After an update, OOSST calculates the old sessions again only while no session is open. Before, a shot could appear late for this reason (NFR-REL-017, `history-writer-guard`).
- An internal error in one History operation no longer stops the saving of the later shots (NFR-REL-017, `history-writer-guard`).
- A file with an unusual name in the backup folder no longer stops the daily backup and the Data page (NFR-REL-017, `history-writer-guard`).
- The settings import accepts equipment profiles of an older station, and a second import of the same file adds no profile (FR-SET-011).
- After the import of a session file of an older version, History shows the scores and the metrics of this version at once, not after the next start. The restore of an older backup also starts the recompute (FR-SCO-009).
- Custom targets with inward gauging: a ring that is smaller than the projectile gives no score. Before, each shot scored this ring at any distance (FR-SCO-002). The built-in targets were not affected.
- Each error answer of the REST API has the JSON error body with a code and a message (FR-NET-008, `json-error-bodies`). An API path that does not exist gets 404, and not the page of the UI.
- The timeline lanes keep the zoom while the session runs (FR-REP-003).
- Camera page (FR-CAP-002, FR-CAP-006): a slow camera cannot show its controls or modes under another camera, a control does not move back to an older value, and a change is not lost when you leave the page at once.
- Settings and Coach (FR-SET-005, FR-SHOT-012): the version list and the what-if table do not show data of a former calibration profile or session.
- Settings and History (NFR-USA-005): after a failed read, the page shows the error and not "Loading..." without an end.
- A backup that a full disk or a power loss stops does not count as a backup, and a damaged backup is not restored (FR-DATA-006).
- A restore of a backup keeps the paired clients of now. Before, a revoked client could connect again (FR-DATA-006, FR-NET-006).
- A session that was open at the time of a backup is `recovered` after the restore, so it can be deleted (FR-DATA-006).
- The daily backup does not delay the saves of a session (FR-DATA-006, NFR-REL-002).
- The Data page counts more than 500 sessions (FR-SET-009).
- A restore of the library and "Delete all sessions" cannot run during a session that starts at the same time (FR-SET-009).
- A restore keeps a session that the user discarded some seconds before (FR-SET-009).
- Light theme (FR-UI-006): the lines of the charts have dark colours that agree with the legend.
- On a laptop screen of 1366 × 768 px, the first row of the shot table stays visible in a running session and in the demo (FR-UI-007, FR-UI-010, `live-demo-fits`).
- Live view (FR-UI-007): the time labels of the graphs are whole. On a tablet and on a phone, the metric tiles, the series totals, the session data and the loop panel fit the screen.
- The live values in the Live view use the metric settings of the session, as the shot table does (FR-MET-002).
- A metric setting that changes during a session applies to the next session. Before, it changed the live values of the later shots, and History showed other values (FR-MET-002).
- Late live samples (NFR-LAT-002, FR-DET-009, `live-send-at-once`): the station sends each live message at once. Before, one or two samples per second came 20 to 40 ms late at the browser.
- The last sample before a tracking loss reaches the live view one frame after its capture, and not up to 100 ms later.
- The New session dialog keeps the selected target when a state message comes (FR-SES-001).
- The metric columns of the Live view are correct after an exclusion (FR-SES-005).
- History opens the most recent session after an old link, and it selects the last shot of a session from the list (FR-REP-001).
- The shortcut K opens the nudge pad only for an open session (FR-LIVE-007).
- When the USB link is too slow for the camera mode, OOSST now names the mode and a mode that fits. Before, it told you to change the exposure (FR-CAP-012, `low-rate-usb`).
- The help text of the metric settings says that a stored session keeps its metric settings. Before, it said that a recompute applies a change to a stored session (FR-SET-006, `metric-help-text`).
- The station opens the selected microphone after a change of the equipment profile, of the microphone setting or of the camera. Before, a running capture kept the old microphone (FR-CAP-009, FR-PRO-002).
- The microphone stays closed when the user stops it while the station opens it (FR-CAP-009, `microphone-stop-race`).
- A start of another microphone stays, also when the station opens the old one again at the same time.
- After a failed start of the microphone in a session, the station does not try to open it again after the end of the session.
- A camera session opens the selected microphone itself (FR-CAP-009, `microphone-with-session`). Before, with real devices, the user had to click **Start capture** after each start of OOSST, or the session detected no shots.
- The readiness checklist does not show "No microphone is selected" for a connected microphone before the first capture (FR-PRO-003).
- The number field of a camera control sends only the complete value to the camera, and accepts a negative value (FR-SET-002).
- The number fields of the target view and of the replay loop can be cleared and typed again (FR-SET-001).
- A second start of OOSST opens the page of the running station and ends (NFR-REL-013, `one-station`). Before, a second station opened the same library and marked the running session as `recovered`.
- `systemctl stop`, a restart of the computer, the logout and the close of the terminal stop the station as Quit does (NFR-REL-012, `orderly-stop`). Before, the station ended at once and lost the last part of the trace of an open session.
- A camera driver that does not answer no longer delays the end of the station.
- A coach sees no teach buttons, because only an owner device can teach a shot. Before, the buttons gave an error (FR-SHOT-005, `owner-controls`).
- A preset has limits for its phases, windows, shots, signals and times. Before, a very large count stopped the station (FR-MOD-005).
- The settings refuse a smallest disc radius above the largest one (FR-SET-001).
- The capture thread has the raised priority also when a session joins the preview of a camera (NFR-PERF-011, `preview-capture-thread`).
- Camera preview during a session (FR-COACH-002, `preview-cost`): with an MJPEG camera, the preview shows the picture of the camera in colour, and the station does not encode each frame again. This saves processor time on a Raspberry Pi.
- The camera preview closes its connection also in Safari. Before, the preview and other requests stopped after 6 opened previews (FR-COACH-002, NFR-PORT-002, `preview-fetch-stream`).
- The camera preview continues when the camera returns after a short loss, or shows why it stopped (NFR-USA-005, `preview-fetch-stream`).
- When the camera preview gives no picture, the Camera page and the preview window show the reason and the next step, for example missing access rights (NFR-USA-005, `preview-reason`).
- An equipment profile without a calibration does not take the zero of the former profile (FR-CAL-015).
- The Progress tab uses the local day of a session, as the date filter of History does (FR-HIST-004).
- Settings → Detection shows "No target in view" when the camera sees no target (FR-DET-014). Before, it gave a warning about the light and the minimum confidence.
- A setting with a list of options, for example the image rotation, shows no number range (FR-SET-001).
- The status footer and the banners check the age of their values each second. Before, an old camera value stayed when the station sent nothing more.
- Calibration (FR-CAL-010): the list of versions shows the roll and the zero with two decimals at most.
- The readiness checklist shows why the microphone or the camera gives no data (FR-PRO-003, NFR-USA-005, `readiness-device-error`), for example when a privacy setting of Windows blocks it. Before, it showed only "The microphone does not deliver sound yet."
- The camera, control and microphone lists have only real entries on Linux: no metadata node of a camera, no headings of the driver, no ALSA device that gives only silence (FR-CAP-001, FR-CAP-005, FR-CAP-009, `real-device-lists`).
- The footer shows "SIMULATED AIM TRACE" only in a simulator session (FR-UI-001, `real-device-lists`).
- The Camera page shows the camera and the mode in use after the station refused a choice (FR-CAP-001).
- The Calibration page does not show the orientation of the former target after a fast change (FR-CAL-002).
- Dry clicks after live shots of the same session are not rejected as too quiet, when the dry shot is taught (FR-SHOT-004, FR-SHOT-015).
- History (FR-REP-005): after a target swap, the replay of an episode without a shot shows the face that was in use. Before, it always showed the first face.
- A promoted shot of a session before 2026-11-17 does not show the trace of the previous shot any more. The samples of such a shot were not stored, so the replay says that no trace is available (FR-REP-002).
- The trace length of a shot without a trace has no value. It was 0 (FR-MET-001).
- The PDF report shows the complete text of long notes and prints letters such as `č`, `š`, `ž` and `€` (FR-PAR-015).
- Quiet clicks near the noise level are not rejected as "not sharp" any more, for example with the preset for very quiet clicks (FR-SHOT-003, FR-PAR-009).
- The cascade detection does not lose its confidence when the distance to the target changes after the scale lock, when the camera is not square to the target, or when the disc is large (FR-DET-002, FR-DET-005). In these cases the centre could also be wrong by 1 px or more.
- Camera page (FR-CAL-004): "Lock scale" refuses a disc that the station is not sure about, and keeps the stored scale. Before, a wrong spot could replace a good scale, and the tracking then stopped.
- Two quick changes of settings (FR-SET-001, `settings-in-order`): the browser sends one change at a time, so the station does not refuse the second change because it arrived first.
- A settings field keeps the value that you type while the station still answers an earlier change (FR-SET-001).
- Settings after a power cut (NFR-REL-009, `settings-survive-power-cut`): the station stores the settings files on the disk before it replaces the former files, so a power cut does not leave an empty file.
- A damaged camera settings file does not block the station. Before, each save failed and the equipment profile did not apply, until a person deleted the file. Now the default settings apply, and the next save keeps the damaged file as `station-settings.v1.damaged.json`.
- A short "outside hold" time (`trace.outside_hold_ms` below 300 ms) does not reject a shot when the target is lost right after the shot (FR-TRK-002).
- A shot in the last moment of the last phase counts, although the session ends before the station decides (FR-MOD-001).
- A rejected sound can become a shot after the end of the session, and after a target change it scores on the correct target (FR-SHOT-011).
- A shot is not rejected with `not_aiming` when recoil or a short camera stall takes the target out of view after the shot (FR-TRK-002, `shot-before-target-loss`).
- The stored A/V offset of a shot is the offset that the shot decision used, also after a tap test (FR-SHOT-008, `shot-time-record`). Before, the row had the offset of the app settings.
- The stored sound onset of a shot is not lost after 200 more sounds, and the stored shot time follows a change of the shot delay.
- A browser or tablet notices a dead connection after 12 s and connects again. Before, it could show old data as connected for minutes after a loss of Wi-Fi or a sleep (FR-NET-002).
- The target swap dialog keeps the error of a refused command (FR-MOD-008).
- A printed target has the local date (FR-TOOL-001), and the Tools page tries again when a target does not load.
- The sound event log shows how many audio snippets the station did not store (FR-SHOT-009, `snippet-counters`).
- The station stores a change on the Sound page also while the capture is stopped. Before, a camera session opened the former microphone with the former threshold (FR-SHOT-013).
- The A/V offset field accepts a negative value (FR-SHOT-013).
- Stored sessions keep the detection confidence and the detection methods of each camera sample (FR-DATA-003, A9, `stored-detection-confidence`). Before, each stored sample had full confidence and no method. The method mask of a cascade detection now has the bits of both methods.
- After a sleep of the tablet or a visit to another browser tab, the page connects to the station at once. Before, it could show old data for up to 12 s, and the start signals could come at a wrong time for up to 40 s (FR-NET-013, `stream-wake`).
- The A/V tap test gives the correct offset at each frame rate. At 60 fps, it was about 5 ms too small (FR-CAL-006).
- The A/V tap test does not use taps with lost frames, and a sound of a neighbour does not block the next tap. The wizard shows why it does not use a sound (FR-CAL-006).
- The A/V tap test finds the taps also when you hold the gun: the normal sway of the aim does not hide the shake any more. It also measures a negative offset, when the sound arrives after the image (FR-CAL-006).
- The number fields of the target editor accept a decimal value that the user types key by key (FR-SCO-008).
- The mean point of impact, the group circles and the session graphs do not use excluded or unscored shots (FR-SES-005).
- The choice of a series or a shot on the target ends with the session (FR-SES-005).
- The totals and the average of the series strip and of the distance panel do not use excluded shots and sighters (FR-LIVE-003, FR-SCO-005).
- The delete of a custom target after a session does not stop later sessions (FR-SCO-008).
- A preset with a missing target in a later phase does not start, and the message names the target. Before, the shots of that phase scored on the face of the phase before (FR-MOD-008).
- The target library refuses a change or a delete of each target that the open session uses (FR-SCO-008).
- Each text has a contrast of at least 4.5:1 in the dark and the light theme. 51 text styles were below this limit, most of them in the light theme (NFR-USA-004).
- Tools (FR-TOOL-002, `tool-loads`): when the list of the disciplines does not load, the view tries again after 5 s. Before, you had to open the view again.
- Tools: a value that you type in the lens calculator stays when the values of the equipment arrive later.
- Top bar (FR-UI-007): on a laptop screen the bar keeps one row when a session runs, so the page does not move when a session starts. On a tablet it needs two rows in place of three.
- One session with damaged data does not hide the other sessions in History and does not stop the start of the station. History shows it with the status `unreadable` (FR-HIST-001, FR-DATA-005).
- On a computer without a sound server, for example a Raspberry Pi without a screen, OOSST opens a USB microphone again after its cable was unplugged. Before, OOSST detected no shot until a restart (FR-CAP-008, `usb-device-return`).
- After you plug the camera in again, OOSST does not tell you to join the group `video` while Linux still sets the access rights.
- UI (NFR-REL-007): an error in one view or in one graph does not make the whole page empty. The part shows the error and "Try again", and the session controls continue.
- Settings → Network (NFR-USA-009, `view-loads`): the error of one failed read goes away when the next read works. Before, it stayed until you left the page.
- Settings (NFR-USA-009, `view-loads`): a slow station gets one read of a list at a time, not a new read every 5 seconds.
- Target detection (NFR-PERF-016, `vision-cost`): a straight edge in the search area, for example the edge of a sheet of paper in a shadow, no longer stops the detection for seconds. A wrong scale also does not stop it.
- The metrics of a brushed time window in History use the speed smoothing of the session (FR-MET-010).
- Calibration wizard (FR-CAL-007): **Accept** is active only for a result that the station accepts, and the error of a short network loss goes away.
- The New session dialog starts with empty notes, tags and conditions (FR-SES-008).
- A loud sound without a session gives no "Shot trigger rejected" message (FR-UI-004). A session that waits for Start still gives it.
- The calibration wizard keeps a zero change or another new calibration value that you make while the wizard runs (FR-CAL-007).
- The calibration wizard closes its camera preview when it ends. Before, some closed previews could stop the page from loading data (FR-CAL-007, `wizard-preview`).
- When the wizard gets no camera picture, it shows the reason and "Try again" (FR-CAL-007, `wizard-preview`).
- The calibration wizard starts on a new station. Before, it asked for a locked camera scale, which is a step of the wizard itself (FR-CAL-007, `wizard-without-scale`).
- The **Target change** dialog locks the scale of a target that the camera has no scale for. Before, the only choice was to skip the break (FR-MOD-008, `wizard-without-scale`).
- Camera frame rate on Linux (FR-CAP-002): the station now opens a UVC camera at the saved frame rate. Before, a mode with a lower rate than the default rate of the camera, for example 60 fps on a 120 fps camera, ran at the default rate: the UVC driver sets the default frame interval when the format changes, and the pipeline set only the format. The pipeline takes its frame period from the frame interval that the driver applies, and it logs a warning when that interval is not the saved one.

### Security

- **Session files:** a prepared `.oosst` file can no longer add a paired device to your station when you import it. In all earlier versions this was possible. After the update, look at **Paired devices** in Settings → **Station** → **Network**, and revoke each device that you do not know (FR-DATA-005, `session-file-limits`).
- An attachment of an imported session can no longer run as a page of the station (NFR-SEC-003, `session-file-limits`).
- The hub refuses a session file that has another session than the hub asked for (FR-HUB-007, `session-file-limits`).
- Input checks of the API (NFR-SEC-003, `api-input-validation`): the station refuses each request body that is not a JSON object. Before, `POST /api/v1/session` with the body `[]` created a session, and `POST /api/v1/audio/start` with an unknown field started the microphone. A test checks each write route.
- One device in the network can no longer use up all connections of the station. Before, 1024 open connections locked out also the browser of the owner. The station now accepts at most 64 connections from one device, and 512 from the network (NFR-REL-016, `connection-limits`).
- A pairing can no longer take the owner role from the owner device of a headless station. Before, another device could then become the owner in the first 30 minutes after the start (FR-NET-012, `keep-owner`).
- A revoke also ends the camera preview of the client (FR-NET-006).

### For developers

- The simulator can show single wrong frames (`camera.spikes`, FR-SIM-001), and the replay gate has two more synthetic datasets (FR-DATA-009, `golden-synthetic-set`).
- The draft release notes have a section "Release checklist" with a link to `RELEASING.md` and lines for the tested cameras, microphones and operating systems (NFR-MAIN-010).
- The soak test runs with all simulated sensors when `OOSST_SOAK_SENSORS=1` is set (FR-SEN-001, `sensor-streams`).
- Simulator: `shots.holes` draws a hole in the target for each shot, and `shots.hole_offset_mm` gives the zero error of the simulated gun (FR-CAL-013, `m10-hole-detection`).
- CI fails when a pull request changes product code and no spec (NFR-MAIN-005). The label `no-spec` skips the check.
- Frame loop of the simulated camera (FR-SIM-001): the scenario field `camera.frame_loop` (frames, default 0, at most 1000) makes the camera render the frames of the first hold once and play them in the hold of each shot, with a frame without the target between the shots. The soak uses 1 s of frames (`OOSST_SOAK_FRAME_LOOP`, 0 turns it off), so on a Raspberry Pi 4 it measures the station and not the render workers of the simulator. The simulator status shows `camera.frames_rendered` and `camera.frame_loop`.
- Real-camera soak (NFR-PERF-010): `nfr_perf_010_real_camera_soak_has_no_pipeline_drops` runs the soak checks with the USB camera `OOSST_SOAK_CAMERA` in the mode `OOSST_SOAK_CAMERA_MODE` (for example `YUYV 640x480 120`), and it also checks that the camera rate is not low. It is the acceptance test of the Raspberry Pi 4 frame rates. `OOSST_SOAK_FORMAT` sets the pixel format of the simulated soak, for example `YUYV`.
- Changelog fragments (NFR-MAIN-011, `changelog-fragments`): a pull request writes its changelog entries in its own file `changelog.d/<change>.md`, so two open pull requests do not have a merge conflict in `CHANGELOG.md`. `cargo xtask version` adds the fragments to the release section and deletes them, `cargo xtask changelog` shows them, and `cargo xtask ci` and `cargo xtask release-check` check them.
- The checks of a pull request do not depend on the speed of the apt mirror (NFR-MAIN-012). Chromium and Firefox use only the libraries of the runner image, and the packages of WebKit come from a cache.
- The checks of a pull request run in jobs at the same time, and only `main` saves build caches (NFR-MAIN-004). `cargo xtask ci checks` and `cargo xtask ci tests` run the two parts of `cargo xtask ci`.
- Each worker of the end-to-end tests has its own station, so tests that run at the same time do not change each other.
- Nightly runs of a branch (NFR-MAIN-004, `ci-release-process`): a push to a branch cancels the manual Nightly runs of its older commits. The runs of `main` and a push that changes only documents cancel nothing.
- The code of the station start, the router, the input loop and the microphone, camera, settings and History routes is now in separate modules (`split-main`). The behaviour does not change.
- Actor load test (NFR-REL-002, `actor-load-own-work`): the limit of 15 ms for a write after a change applies to the work of the session actor, without the disk time of the History writer. The actor does not wait for the disk in a session. The test prints the time of the whole write and of its phases. Project owner decision, 2026-12-22.
- Soak drift check (NFR-REL-002, `soak-drift-floor`): the aim latency p95 at the end of the soak can be 1.1 × the start value or the start value + 1 ms, whichever is larger. At a p95 of 2 to 3 ms, the samples move by 0.2 to 0.6 ms without a trend. Project owner decision, 2026-12-22.
- CI concurrency: a push to `main` no longer cancels the running CI run of `main`; the new run waits. A new push to a pull request still cancels the older run of that pull request. Only one Nightly run is active at a time.
- Diagnostics of the History writes (NFR-REL-002, `windows-write-cost`): `GET /api/v1/diagnostics` shows `history.write_phases_us` (the statements, the commit and the WAL checkpoint of each save) and `history.checkpoints`. The writer does the WAL checkpoint itself, as SQLite did before: a passive checkpoint when the WAL has 1000 pages or more. The soak lines and the actor load test show the values, and the Nightly Windows job runs the actor load test before the soak.
- The API document (docs/17 §4.10) has a table with each REST route, its methods and its role class. A test compares the table with the station (FR-NET-008).
- The key `reserved` of a stream kind in `GET /api/v1/devices/sources`. The station can store each kind of the registry (FR-EXT-001, `sensor-streams`).
- A recording of the simulated devices (`record-raw --simulate`) always has the same number of frames and audio samples, also on a busy computer (FR-DATA-009).
- A replay on a loaded computer keeps its first samples (FR-DATA-009, `replay-first-samples`).
- A `replay` gives the same decisions when its audio starts late (FR-DATA-009).

## [0.8.6] - 2026-12-20

### Added

- Raspberry Pi without a screen (FR-NET-003, NFR-INST-010, Q-PI-4): `oosst-station --headless` opens no browser and no tray icon, and turns LAN access and mDNS on at the first start. For `network.owner_claim_minutes` (default 30) after the start, the first device on the network that selects "Set up this station" becomes the owner, while no owner exists (`GET` and `POST /api/v1/pairing/claim`). `oosst-station reset-owner` removes the owner devices. The `.deb` has the systemd unit `oosst.service` and its user `oosst`; the package does not turn the unit on (`sudo systemctl enable --now oosst`). The library is schema version 12, so `paired_client` can hold the owner.
- Station discovery of the hub, part 1 (FR-HUB-002): the hub finds the stations that advertise `_oosst._tcp` with mDNS, and `GET /api/v1/hub/stations` lists them sorted by lane, with the station id, the name, the address and the state (online, or offline with the last time seen). The hub uses only loopback, private and link-local addresses, and it refuses and counts each other address. The hub does not advertise itself.
- arm64 Linux packages (NFR-INST-009): on an arm64 host, `cargo xtask package linux` makes `oosst-<version>-linux-aarch64.tar.gz` and `oosst_<version>_arm64.deb` for the Raspberry Pi station. The release workflow builds them on `ubuntu-22.04-arm` and adds them to the release with their lines in `SHA256SUMS`. A failed arm64 build does not stop the x86-64 release.
- Hub mode (FR-HUB-001): `oosst-station --hub` starts the station as a range hub. The hub opens no camera and no microphone, owns no shooting session and keeps its settings and library in the subfolder `hub/` of the data folders. It refuses the session and device commands and routes with `not_supported_in_hub_mode`, and `GET /api/v1/info` gives `mode` `hub`. `--hub` with `--simulate`, `record-raw` or `replay` stops with an error.
- Station discovery of the hub, part 2 (FR-HUB-002): the owner adds a station by its address with `POST /api/v1/hub/stations`. The hub reads the station id from `GET /api/v1/info` of the station, follows no redirect, and keeps the list in `hub-stations.v1.json`. `GET /api/v1/info` now gives `station_id`, `station_name` and `lane_number`.
- Metric presets (FR-MET-011): the panel "Metrics & graphs" has the select "Metric preset" with Default, Aiming, Shot release and Scoring, and the button "Reset to default". A preset sets the visible shot metrics only. The select shows "Custom" when you change one metric. "Reset to default" sets "Control window", the metrics, the graphs and "Raw diagnostic metrics" to the defaults. The core defines the preset sets once, and the UI reads them through `metric_presets_json`.
- Simple and advanced mode (FR-UI-008): the switch "Advanced mode" is in the heading of each settings group and of Diagnostics. A new browser starts in the simple mode. The simple mode hides the advanced settings, the driver details of the camera controls, the debug view, the detection method statistics, the simulator controls and the technical cards of Diagnostics. A hidden setting still applies. A group shows "Advanced settings changed: N" when hidden settings are not the default, with a button that shows them. The browser keeps the mode in `oosst.v1.view.ui_mode`.
- Simple mode in the Live view and in Tools (FR-UI-008): in the simple mode, the target toolbars and the Live "Display options" panel show only the basic settings: trace colours, shots, auto replay, trace length, shot marker, scores, rings and zoom. The Tools view shows only the discipline, the practice distance, the eye height, the paper and the copies, and each tool still gives its results. "Display options" and the Tools view have the switch "Advanced mode" and show "Advanced settings changed: N" for hidden settings that are not the default.
- Setting levels (FR-UI-008): the settings schema marks each setting `basic` or `advanced` in the field `x-oosst-level`. 36 settings are basic, for example the camera, the orientation, the zero, the microphone threshold, the theme and the lane. All other settings are advanced. A test fails for a setting without a level.
- History write timing (NFR-REL-002): `GET /api/v1/diagnostics` shows the duration of each History write (`history.write_us`), the time that the session actor waits for a commit (`session.history_wait_us`) and the bytes of the last `snapshot_json`. Each value has the last value, the largest value of the last 5 s and the largest value since start. The soak prints these values in each line. The Nightly soak jobs upload the station log after a failure.

### Changed

- Detection settings in % of the image width (FR-DET-001, FR-DET-002, FR-DET-008, core and station): `gate.jump_pct` (default 0.5), `d1.r_min_pct` (0.8), `d1.r_max_pct` (25) and `d2.inlier_tol_pct` (0.08) replace `gate.jump_px`, `d1.r_min_px`, `d1.r_max_px` and `d2.inlier_tol_px`. The core converts each value to px with the width of each frame, so one value fits all camera modes. The station converts stored px values: a former default becomes the new default, and another value converts with the width of the saved camera mode, else with 1280 px. A stored session converts with the width of its frames and keeps its px values. The station logs each converted key with the old and the new value.
- Detection settings in % of the image width, UI and documents (FR-DET-001, FR-DET-002, FR-DET-008): Settings → Detection shows the unit "% of image width" next to "Jump tolerance", "Minimum radius", "Maximum radius" and "Inlier tolerance", and the px value of the active camera mode, for example "6.4 px in the active camera mode (1280 px wide)". Without an active camera mode, the field shows only the unit. The schema marks these keys with `x-oosst-unit: "pct_width"`, and the UI converts with the core function `pct_of_width` through WASM. docs/design 08, appendix A and the user guide page "Settings" give the new units.
- Actor load test (NFR-REL-002): at 900 shots, the test `nfr_rel_002_actor_load_at_900_shots` asserts a shot p50 of at most 2 ms and a write-after-a-change p50 of at most 15 ms. These absolute limits replace the 2 × rule for these two steps (project owner, 2026-12-19).
- Shot trigger (FR-SHOT-004, FR-SHOT-007, FR-SHOT-015, core): before you teach, each shot counts as live (`shot.untaught_fire_kind`). One gate set `shot.gates.session`, `level`, `refractory`, `aiming`, `relative_level`, `fingerprint` and `recoil` replaces the gates of each fire mode. G6 is off by default, and G7 checks only live cartridge shots. `shot.delay_us.dry` and `shot.delay_us.live` replace the delays of each fire mode. The core function `settings::migrate_shot` converts the former keys of stored settings and reports each converted key for the log.
- Shot labels in the core (FR-SHOT-015): the core function `audio::classify` labels a sound candidate live or dry from the taught dry and live fingerprints, with the similarity to each. The gun type of the equipment profile gives the fire mode of a live shot: `air` for air guns and `other`, `cartridge` for .22 and centre-fire guns.
- Shot labels in the station (FR-SHOT-004, FR-SHOT-007, FR-SHOT-015): the station labels each sound candidate live or dry and takes the delay of that fire kind. Each shot stores its fire mode: `dry`, or for a live shot the fire mode of the gun type of the equipment profile (`air` without a profile). The session fire mode comes from its shots and is `mixed` when they differ. The sound log has the fire kind and the similarity to each taught fingerprint.
- Teach run (FR-SHOT-005): "Learn my shot" is now a teach run of one fire kind, dry or live: `POST /api/v1/audio/fingerprint/teach`, then `POST /api/v1/audio/fingerprint/teach/finish`. The run keeps the last 10 candidates that pass G2 and G3 and needs at least 5.
- Stored shot data (FR-SHOT-004, FR-SHOT-005, FR-SHOT-007, FR-SHOT-015, A12): the station converts the stored settings, fingerprints and sessions of 0.8.5 to the one gate set and the delays of each fire kind, and logs each converted value. The library is schema version 11. The app settings file is now `settings.v2.json`, and the station keeps the `settings.v1.json` file of 0.8.5 unchanged for a rollback.
- Fire mode in the API (FR-SES-001, FR-PAR-014, FR-SHOT-015): `fire_mode` in `POST /api/v1/session`, in the WebSocket command `session.new` and in `POST /api/v1/audio/start` gives 400. `POST /api/v1/sessions/{id}/shot-delay` takes an optional `fire_kind`, `dry` or `live`, and moves only the shots of that kind. The progress entries have `dry_shots`.
- Sound page (FR-SET-003, FR-SHOT-004, FR-SHOT-005): the fire mode select is removed. "Teach your shots" has the select "Shots before teaching count as" (Live or Dry), and the buttons "Teach live shot" and "Teach dry shot" with the state of each fingerprint. A teach run shows "Live shot: 2 of 5 shots", and "Save" is on after 5 shots. The advanced mode shows the seven gate switches with plain names, for example "Gun aims at the target", and the shot delay of live and of dry shots. The refractory time is now a basic setting. The permission row `audio.fingerprint.train` is removed; the teach routes are for the owner.
- Views of the fire kind (FR-SES-001, FR-PAR-014, FR-PRO-002, FR-SHOT-015): the New session dialog has no fire mode field. History shows one "Shot delay" input for each fire kind of the session, for example "Shot delay of live shots (µs)", and applies it to the shots of that fire kind only. The sound log of the Coach view shows the fire kind of each sound and the similarity to the taught live and dry shots. The equipment form shows "Live shots: air" or "Live shots: cartridge" next to the gun type.
- User guide (FR-SET-003, FR-SHOT-005, FR-SHOT-015): "Set up the camera and the microphone" has the steps "Teach your shots" and a screenshot of the Sound group. The pages of sessions, History, the Coach view, the settings, the metrics and troubleshooting use the fire kind in place of the fire mode, and the glossary has "Fingerprint" and "Fire kind".
- Bench gate (NFR-PERF-002): `cargo xtask bench` allows the p50 of each vision stage up to 15 % above its scaled budget. The p95 check has no margin. Before, the gate failed on some CPU types of the CI runners, although the code was not slower.
- Settings pages (FR-SET-001): the Camera page shows the preview and the camera controls only. The threshold, "Find target", "Lock scale" and the zero are on the Detection page and on the Calibration page, next to the detection result. The selects and number fields outside a settings field have the height and the font of a settings field. The input select of Sound and the intro text of "Scoring and metrics" use the normal text size, and "Stop capture" stays on one line. A button that deletes something after a confirmation is red, and a button in a table uses the UI font.
- Settings apply at once (FR-SET-001): the settings pages have no Apply buttons. A valid value applies when you leave the field or press Enter, and a select or a checkbox applies at once. An invalid value shows its problem and is not sent. Each group keeps one "Reset to defaults". The capture mode, the zero and the orientation also apply at once.
- Settings fields (FR-SET-001): all settings pages use one field style with one height and one font. The hint of each field has one format, for example "Default 7. Range 0 to 50.", and an enum shows its translated name, for example "Default Centre to shot." instead of "Default center_to_shot.". The source line shows only for a value that is not the default.
- Texts of the UI and the user guide (FR-UI-006, NFR-USA-007): 77 messages use shorter sentences, the active voice and the words of the glossary. For example, "control window" is now "control time", "ISSF-conform" is now "Conforms to ISSF rules", and the reasons of a rejected sound say what failed. Messages do not show requirement ids or design document references. The UI and the user guide use British spelling.
- Headings (FR-UI-006): the small upper-case labels above 24 headings are removed, for example "PROFILES" above "Shooters" and "SETTINGS" above each settings group. The labels that give information stay: the camera back end, the status of a saved session, the time axis of the live graphs, the simulator mode and the end of a session.
- Text size (FR-UI-006): no text of the UI is smaller than 11 px. Before, labels, units and chart axes used 7 px to 10 px. The labels of the live metric tiles use the UI font, so that they stay whole.
- Look of the UI (FR-UI-006): menus, popovers, dialogs and toasts have one soft shadow, also in the light theme, where they had a white shadow before. The session bar and the target stage have a solid background, the status lights do not glow, and the UI uses the system font. Headings use sentence case, and the readiness checklist and the device selects use the text size of the panels around them.
- Settings (FR-CAL-008, FR-DET-004, FR-NET-007 removed, A12): the settings `lens.k1`, `lens.focal_px`, `d4.enabled` and `network.https` and the value `D4` of `detector.primary` and `detector.consensus_set` are removed. A stored settings file, equipment layer, settings import or session with them still loads. The station logs each removed key and each changed value. A `detector.primary` of `D4` becomes the default `D1`.
- Readiness in the top bar (FR-PRO-003): the Live view has no readiness card. When no session runs, the top bar shows the worst readiness status, "Ready", "Check" or "Not ready", and a click, Enter or Space opens the readiness checklist as a popover. Escape or a click outside closes it. While a session runs, the top bar shows the input source.
- Readiness line (FR-PRO-003): when a readiness item fails, the Live view shows one banner line with the next step of the first failed item, "+N more" for the other failed items, and one "Open settings" button. A station banner of the same settings group gives no second line. An item that needs a check gives no line.
- Composite (FR-COACH-003): the Live view has no Composite tab. The side panel has the tabs Shots, Statistics and Session graphs. The Composite panel of the Coach view keeps the composite, and the G key keeps the group overlay of the live target.
- Controls (FR-UI-009): each button, text or number input and select of the UI has one height (32 px), one font (the system font, 12 px), one padding and one border, from the design tokens. A select no longer uses the font of the browser, and the controls of one row align on one line. A web test fails for a control style with a literal size or font outside `theme.css`.
- History session page (FR-UI-009): the action row has Shot group, "Shot delay (µs)" with its input, Apply delay, Export and Delete session on one line with one height. Each label is beside its control.
- History totals (FR-PAR-007): the History session page shows the totals and the group values only in the session info panel. The summary grids under the header and the tile row are removed, and the analysis options have no "Group statistics" and "Timing statistics" switches. The info panel also shows the best shot, the worst shot and the score SD, and "Average time per shot" is now "Pace (average time per shot)". A stored view preference with the removed switches still loads.
- History sub-tabs (FR-HIST-001…004): History has the tabs **Sessions** and **Progress**. Progress shows the progress chart, the personal bests and the training calendar at the full width, for the sessions of the filters. The sidebar has only the filters and the session list, with one filter per row, so no filter clips its text. The browser keeps the tab in `oosst.v1.view.history.tab`.
- Progress chart (FR-HIST-002): the x axis shows dates in the date format of the browser and not day numbers. With the grouping "Session", the points are in the order of their start time, so the line no longer goes back on a day with more sessions. The legend shows the newest value, or the value under the pointer, and no longer "--". The progress route `GET /api/v1/history/progress` has the new field `started_utc`.
- History tables (FR-UI-009): each table of the History session page has the full width of its panel and scrolls inside the panel when it is wider. No table clips its text, for example the column "MPI X/Y mm" of the series table.

### Fixed

- Build on Linux arm64 (NFR-PORT-006): the name of a V4L2 camera control no longer casts `c_char` to `u8`. On aarch64 `c_char` is already `u8`, and clippy refused the cast.
- Setting ranges (NFR-MAIN-003): the fields of the refractory time, the A/V offset and the trace length take their range from the settings schema. The threshold has no fixed fallback values. A test fails when a settings control has a fixed `min` or `max`.
- Device access hint on Linux (NFR-INST-005): Diagnostics and the start log show "Join the groups video and audio" only when no camera node or no microphone node gives your user read and write access. Before, the hint showed also when logind gave your user access through an ACL entry, which is the case on most desktops.
- Diagnostics (FR-SET-010): the values of the Station card show on one line. Before, a permission warning took the label column of the card, and each value showed one character for each line. The version shows only in About, not also in the Station card.
- Microphone selection "Automatic" (FR-CAP-009): when the camera comes back after an unplug, or when you select the camera after the capture started, the station opens the camera microphone within 2 s. Before, the station kept the microphone of the computer, which also hears other shooters.
- AppImage (NFR-INST-007): the AppDir has the PNG icon `oosst.png`, so `appimagetool` makes a valid `.DirIcon`. Before, the 0.8.5 build warned that `.DirIcon` is not valid, and a future `appimagetool` refuses to build such an AppImage.

## [0.8.5] - 2026-12-13

### Added

- Keyboard access (NFR-USA-003): a "Skip to main content" link is the first control of each page. The tab lists of the top bar, the Live session panels, the scope graphs, the preset editor and the target editor react to the arrow keys, Home and End. The dialogs take the focus when they open, a modal dialog keeps it, Escape closes the dialog, and the focus goes back to the control that opened it. The Target change dialog has no Escape, because the session waits for a decision. Each focused control shows the amber focus ring, also the scroll areas, the date fields and the fields of the New session dialog.
- User guide (NFR-USA-007, NFR-USA-008): the pages `use/tools.md` and `use/diagnostics.md` describe the Tools view and the Diagnostics view, and the History page describes the shot delay of a saved session. The Help link of the Tools view and of the Diagnostics view now opens these pages; before, it opened the start page and the troubleshooting page.
- Cameras on Windows (experimental): the Media Foundation adapter lists USB cameras with a stable id, finds a connected camera without an open of the device, reads and writes the KS camera controls, reports and selects the modes, and captures frames for sessions and the setup view with the asynchronous source reader. Tested on Windows 10 only.
- Microphones on Windows: the station reads the USB identity of each input from the device tree, so the automatic microphone selection finds the camera's microphone by its USB vendor and product id, as on Linux (FR-CAP-009). Before, only a match of the camera name in the input name was possible.
- Status icon on Windows (NFR-INST-002): an icon in the notification area of the taskbar shows the station state (Ready, Session runs, Session paused, Camera lost). A click opens the UI, and the right-click menu gives Open UI and Quit. `--no-tray` and `OOSST_NO_TRAY=1` disable it, as on Linux.
- Windows installer (NFR-INST-001): the release has `oosst-<version>-windows-x86_64.msi`. It installs OOSST for the current user without administrator rights, in `%LOCALAPPDATA%\Programs\OOSST`, with the start menu entries "OOSST" and "OOSST simulator". An uninstall keeps the library and the settings. The Windows README and the install page of the user guide describe the camera, the microphone, the tray icon and the msi.

### Changed

- Tests (NFR-PORT-002): the Ubuntu CI job also runs the live and replay viewing tests (tag `@viewing`) on Firefox and WebKit. `OOSST_E2E_BROWSERS=firefox,webkit` selects these projects in `web/playwright.config.ts`; without it, `npm --prefix web run e2e` runs the Chromium projects as before.
- Texts for Windows: the `--tray` help of the station and the camera preview hint no longer name only Linux or V4L2.
- Windows texts (NFR-PORT-001, FR-NET-001, FR-NET-003): Settings → Camera and the device cards name the real camera back end (Media Foundation on Windows, V4L2 on Linux, Simulator) from the new `platform` of `GET /api/v1/info`; before, Windows showed "VIDEO4LINUX" and "No V4L2 devices found". A microphone that the Windows privacy settings block gives "Windows blocks access to the microphone …" in place of "access denied". With LAN access on, the Network section on Windows tells that Windows Defender Firewall must allow `oosst-station.exe` on private networks, with the program path and the `netsh advfirewall` commands for an administrator (`firewall` of `GET /api/v1/network`); the user guide has the steps. The QR code address puts the Windows adapters of Hyper-V, WSL, VirtualBox and VMware after the Wi-Fi and Ethernet adapters.
- Settings view (FR-SET-013): the settings are in seven groups (Camera, Detection, Calibration, Sound, Scoring and display, Library, Station), and the view shows one group at a time. A vertical tab list selects the group, also with the arrow keys, Home and End. The address shows the group (`#settings/<group>`), and the browser keeps the last group. "Open settings" of the readiness list opens the group that fixes the item. The detector parameters are in a closed "Advanced parameters" part, and a settings form puts its fields in columns. The user guide has a new page "Settings".
- API (NFR-SEC-003): a JSON request body with an unknown field, a missing field or a wrong type now gets 400 `invalid_args` with the JSON error body; before, the answer was 422 with plain text. The session, data, equipment, zero, audio and camera requests now refuse an unknown field; before, the station ignored it.
- Datasets (FR-DATA-009): `record-raw --simulate` records without data loss, also under CPU load. The simulated camera delivers each frame of the scenario, the simulated devices and the recorder wait for the pipeline, the simulated microphone does not run ahead of the simulated camera, and the recording ends when the frames and the audio reach the end of the duration. A safety limit of 10 × the duration plus 30 s ends a recording with `complete: false` and `notes` `safety_limit`, and `record-raw` exits with an error. The console line shows the late frames and the recorder waits. Live sessions with the simulator and recordings with a real camera do not change.
- API (NFR-SEC-003): the station now sets its request body limit of 2 MiB explicitly and tests it. A larger body gets 413 with the JSON error body and the code `too_large`; before, the answer was plain text. The session file import keeps its limit of 1 GiB.
- Nightly soak (NFR-REL-002, NFR-PERF-001): the Nightly workflow runs the 2 h soak at 100 fps (`OOSST_SOAK_FPS`), because its runner cannot render the simulated camera at 250 fps. The aim latency limit of the soak is 25 ms plus one frame period. The 250 fps soak on the idle development host is a step of the release checklist.
- Windows soak (NFR-REL-002): the soak test measures the memory of the station on Windows (the working set, and the private bytes in the log); before, it read Linux `/proc` only and used 0 kB on Windows. A failed memory measurement now stops the soak. The Nightly workflow runs the 2 h soak at 100 fps also on `windows-latest`, with the same limits.
- Session memory (NFR-REL-002): the session actor keeps the aim samples of each shot for the metrics patch in a compact form (24 bytes for each sample, not 40). A session of 900 shots keeps 7.6 MB, not 12.6 MB.
- Session history (NFR-REL-002, FR-DATA-002): the shots of the session snapshot are shared records. A full write copies pointers, not the shots, and the writer formats only the shot rows that changed. At 900 shots a full write after a change takes 7.5 ms in the session actor, not 12.8 ms.
- Session history (NFR-REL-002, FR-DATA-002): a full write serialises only the shots that changed, and puts the kept text of the other shots into `snapshot_json`. The stored text does not change. The link of the shot rows to their episodes and sound events checks only the rows that wait for a link, not all shot rows. At 900 shots a full write after a change takes about 6.5 ms in the session actor, not 8.9 ms.
- Session engine (NFR-REL-002): the station gets the allowed session actions from one check for each command in the core, without 26 copies of the session state. At 900 shots a state message takes 0.12 ms in the session actor, not 1.1 ms.
- Live session (NFR-REL-002, FR-SHOT-006): the station computes `shot.metrics_patch` outside the session actor, and only for the shots whose centre inputs changed. At 900 shots a shot takes 0.5 ms in the session actor, not 29 ms. The patch can come some milliseconds after `shot.created`, and the next periodic write stores its values.
- Live session (FR-MET-002): after a placement correction, a promoted shot or a delete, restore, exclude or include of a shot, the station computes the metrics of the changed shots again from the stored samples, as the recompute job does, and sends them in `shot.metrics_patch`. Before, the live values differed from History: a correction patched only the centre values, and a promoted late shot had no trace values. `GET /api/v1/diagnostics` counts failed computations in `session.metrics_job_failures`.
- Metrics (FR-MET-002, Q-MET-5): `interval_s` of a shot now uses the latest shot before it that counts in the results, also in History and in the recompute job. Before, History used the shot before it in the list, and the recompute job the shot with the next lower number, so a deleted or excluded shot gave other values than in the live session.
- Station (NFR-REL-002, NFR-LAT-001): the input loop asks the session actor each 20 ms for the session fields that it reads, not for a copy of the whole snapshot with all shots. The copy grew with the session and stopped the actor 50 times each second, while the camera samples waited.
- Diagnostics (NFR-REL-002, NFR-LAT-001): `GET /api/v1/diagnostics` shows the aim latency in three stages, `session.aim_latency_stages_ms`: frame time to the end of vision, end of vision to the session actor, and the work in the actor. The soak test prints them each 5 min, and the actor load test prints the parts of each actor step.
- Cameras on Windows (FR-CAP-002): the camera list and the modes report now give the USB link speed (for example 480 Mbit/s), so each mode shows its bandwidth level against the USB budget and a lower mode when it does not fit. Before, the level on Windows was always `unknown`.
- Cameras on Windows (FR-CAP-001): a USB camera with a microphone now gets the serial number of its USB device, as on Linux. Its id, for example `usb-32e6_9221-251226001-index0`, no longer changes when the camera is connected to another USB port.
- Tests (NFR-INST-006, NFR-INST-008): the `--version` line and the refusal of a newer history database have tests with the requirement ids. The behaviour does not change.
- CI (NFR-MAIN-004, NFR-PORT-002): a failed gate on Windows now blocks a pull request, as on Linux. The Windows job runs the Playwright suite on the installed Edge (`OOSST_E2E_CHANNEL=msedge`); the Linux job keeps Chromium.
- Protocol (FR-NET-010): each `shot.created`, `shot.updated` and `shot.metrics_patch` message has `shots_revision`, the revision of the shot list after the change. `shot.created` also has `index`, the place of the shot in the full list. The session snapshot has `shots_revision` and `shots_offset`. A placement correction that the engine cannot rescore still sends `shot.updated`.
- The UI keeps the full shot list of the live session itself (`web/src/liveShots.ts`). It applies each `shot.*` message by revision, also `shot.metrics_patch`, and loads `GET /api/v1/session` again after a missed message or a `gap`.
- Protocol (FR-NET-010, docs/17 §3.4): each `state` message, the `welcome` snapshot and the `snapshot` reply have only the last 20 shots of the live session, with `shots_offset`. Before, they had all shots: about 2.8 MB of JSON at 900 shots, about once each second. Client authors: get the full list from `GET /api/v1/session`, and keep it with the `shot.*` messages and `shots_revision`.
- History (FR-DATA-002): when the live session did not change since the last write, the periodic write stores only the new trace samples and the session duration. The full session snapshot is written after each change and at least every 10 s. Before, the station wrote the full snapshot each second, also without a change: about 1.7 MB at 900 shots, while the session actor waited. A recovered session can now be up to 10 s old in its clock and timer; its shots and samples are complete.
- Station (NFR-PERF-009): the async runtime has 4 worker threads, not one for each processor core, and each station thread has a name (`top -H` and `/proc` show it). `GET /api/v1/diagnostics` shows `station.runtime_workers`. The soak and the CPU test print the CPU time of each thread name.
- Protocol (FR-NET-011, docs/17 §3.4): each `state` message and the `welcome` and `snapshot` replies carry the last 20 `episodes` and the last 20 `sound_events`, with `episodes_offset` and `sound_events_offset`. `GET /api/v1/session` keeps the full lists. The station writes each `state` message once as JSON text, and it copies only the changed episodes into the snapshot. The sound log and the rejected-shots list of the UI keep the older events of the session.
- Camera pipeline (windows-support 2.1): the first-frame and loss timeouts, the preview JPEG and the start mode move from the V4L2 adapter into the shared camera code, for the Windows adapter. The behaviour on Linux does not change. The pure stream part of the Media Foundation adapter (`camera/mf_stream.rs`: modes report, stride, drop count, error texts) has its tests on Linux.
- Updated dependencies (Rust): qrcode 0.15.0, if-addrs 0.16.0, windows-sys 0.101.0, mdns-sd 0.22.1, zune-core 0.5.4, `zstd` 0.14 (zstd 1.6.0), `miniz_oxide` 0.9, `tokio-tungstenite` 0.30 (tests only), `ksni` 0.3.8 and `sha2` 0.11.3.
- Updated dependencies (web): lucide-react 1.89.0, vite 8.4.2, typescript-eslint 8.75.0, `globals` 17.15, `@types/node` 22.20.7 and TypeScript 5.9 (development only). The PDF writer returns a `Uint8Array<ArrayBuffer>`, which TypeScript 5.7 and later need for a `Blob`.

### Fixed

- History statistics (FR-REP-002, NFR-PORT-002): the score trend chart is no longer built again on each render. Before, a History replay built a new chart in each frame, and in WebKit (Safari) each new chart moved the page by about 20 px, so a click on Next shot during a replay could miss the button.
- Trace replay (FR-REP-002): the playhead now reads `performance.now()` in each animation frame. Before, it used the time stamp of the frame callback. In a loaded Windows 11 VM that time stamp stayed the same for more than 1.5 s, and it was up to 1.4 s behind `performance.now()`. The replay then stopped, or showed a point before the start of the loop window. The playhead also never moves back before the position where the replay started.
- A paused camera session no longer shows the error banner "Camera lost: no frames". The station stops the camera capture during a pause, so the camera is not lost. The camera and microphone loss banners still show during a pause.
- Microphone loss (FR-CAP-008, FR-CAP-009): the station now shows the loss of a microphone within 1 s also on Windows. Before, the close of a removed USB microphone blocked for about 2 s, and the loss showed 2 s after the last audio. With no audio input at all, the loss reason is now "Microphone lost: no audio input is connected" (before: "generic"), and the input shows as not connected.
- The import of a `.oosst` file with Replace now stays in the library when the replaced session is the last session of Live. Before, the station wrote the old session over it again within 1 s.
- An import of a file of the session that you just ended now gives "identical". Before, the station could save the ended session again and the import gave a conflict.
- Replace of the session that runs in Live now gives an error. End the session, then replace it.

### Security

- `serde_json` 1.0.157 fixes RUSTSEC-2026-0649 (a `RawValue` from a map could hold more than one JSON value) and RUSTSEC-2026-0650 (stack overflow in the parse of deeply nested input).

## [0.8.0] - 2026-12-04

### Added

- Live aiming trace with time, speed, score-zone and group colours; replay with a transport, loop window and speeds; quick replay of the last shot.
- Shot detection from the sound with dry-fire and live-fire modes, sound fingerprints and an A/V tap test.
- Camera setup on Linux (V4L2), target detection and tracking, and a calibration wizard (orientation, scale, roll, A/V offset, MPI zero).
- Sessions with match presets, sighters, series, timers and signals; a preset editor; a coach view with LAN pairing.
- Hold and release metrics, group statistics, timeline lanes with brush selection, scope graphs, charts, trace overlays, non-shot episodes.
- History with filters, progress charts, personal bests, a training calendar and the comparison of two sessions.
- Exports: CSV of shots and traces, JSON summary, target PNG and SVG, `.oosst` session files with import, and a PDF report.
- Settings: settings file export and import, the source of each setting, scoring and metrics forms, display options, a light theme, custom targets with an editor.
- Data page: automatic daily backups (the newest 7 are kept by default, `storage.backups_keep`), backup now, restore and delete all sessions.
- Tools: reduced-distance, height and lens calculators, and a target print tool.
- User guide in `docs/user/`.
- Import of a conflicting `.oosst` session as a copy with new ids (Replace, Copy or Cancel).
- An experimental Windows zip (`oosst-<version>-windows-x86_64.zip`) with the station and the simulator. Cameras do not work on Windows yet.

### Changed

- The camera pipeline and the simulated camera run on every platform; the V4L2 adapter is Linux-only.
- The simulated camera renders and encodes its frames ahead of time on 2 to 4 worker threads. Before, one thread could not keep 250 fps and skipped frames on a busy machine.
- JPEG encoding is in the new crate `oosst-codec`, built optimised in dev builds (ADR-018).
- The station sets a 1 ms timer resolution on Windows.
- `cargo xtask version` also moves the "Unreleased" entries of this file to the section of the new version.
- Updated dependencies: `rand_core` and `rand_chacha` 0.10 (the same random streams), `criterion` 0.8, `jsdom` 31, `prettier` 3.10, `typescript-eslint` 8.74, the GitHub actions `checkout`, `setup-node`, `upload-artifact` (v7) and `download-artifact` (v8).
- Updated dependencies: React 19, `lucide-react` 1.x, ESLint 10 with `eslint-plugin-react-hooks` 7 (the React Compiler rules stay off, see `openspec/GAPS.md`), `rusqlite` 0.43, `base64` 0.23, `mdns-sd` 0.22, `rust-embed` 8.14, `arc-swap` 1.9.5.

### Fixed

- A recompute of a stored session changed some stored positions in the last digit. JSON numbers now read as the nearest value.
- After "delete all sessions" or a backup restore, the held ended session was written to the library again.
- A shot whose follow-through was open at the session end changed the stored session after the end.
- A new aiming episode could leave the replay playhead on the new trace.
- The flicker alias used the mean frame rate, which dropped frames made too low.
- Free disk space on Windows was not read.
- A system without audio devices made the audio device list read a null pointer.
- `oosst-station record-raw` could run past its duration when the frames came as fast as it wrote them.
- `oosst-station replay` gave other shot decisions when the CPU was busy. A replay now drops no frame and no audio sample, its timeouts follow the recorded data, and it fails with the counts when it loses data.
- A shot decision could reach the session before the camera samples that it used, and the re-arm rule then rejected the shot.
- The calibration wizard said "The wizard result is not stored" twice.
- The memory of a long session grew with each shot: the station kept a copy of the whole aiming episode for each shot.
- During a session, the Settings, History, Tools and Diagnostics views rendered again many times per second, and the page reacted slowly.
