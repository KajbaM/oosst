# Design: settings-layout

## Context

`web/src/CameraSettings.tsx` renders the whole Settings view. It holds the state of the camera device, the preview, the target of the scale lock and the orientation. The detection, calibration and preview sections read this state. The other sections are independent components.

## Decisions

### D1. Seven groups in setup order

| Group | Sections |
|---|---|
| Camera | Camera device (owner), Camera preview, Camera controls, Capture mode (owner), Devices |
| Detection | Camera preview, Detection methods (with the closed "Advanced parameters"), Tracking and detection |
| Calibration | Camera preview, Calibration (profiles, versions, orientation, wizard) |
| Sound | Microphone (meter, thresholds, gates, fingerprint, event log, stereo input) |
| Scoring and display | Scoring and metrics, Trace behavior |
| Library | Shooters, Equipment, Targets, Presets |
| Station | Station settings, Network (owner), Data (owner), Settings file |

Each group has content for the `owner` and the `coach` role. The `viewer` has no Settings view. So the tab list always shows the seven groups.

The group names do not contain "Settings". The e2e tests select the top bar tab with `getByRole('tab', { name: 'Settings' })`, which matches a part of the name.

### D2. Vertical tabs, not links

The Tools view uses links with `aria-current`. The Settings view uses the tabs pattern because the owner asked for tabs and keyboard operation. The panel is one `tabpanel` with `aria-labelledby` set to the selected tab.

### D3. One group in the DOM, the preview band kept

Only the sections of the selected group are mounted. This makes the DOM small and stops the requests of the hidden sections. Unsaved changes of a form are lost when the user changes the group. This is the same as before for a change of view.

The preview band is the exception. It is one element for Camera, Detection and Calibration. It is hidden (`hidden`) in the other groups, so its state (threshold, target, zero inputs) stays. The `CameraPreview` element is mounted only in the vision groups, so the MJPEG stream stops in the other groups.

The orientation that Settings → Calibration loads is kept with its target id. For another target, or before the Calibration group opens, the preview reads the current calibration itself (`CameraPreview` without `orientation`).

### D4. Selection source

At mount, the group comes from the hash `#settings/<group>`, then from `oosst.v1.view.settings.group`, then `camera`. Each selection writes the view setting and replaces the hash (`history.replaceState`, no new history entry). A `hashchange` selects the group while the view shows. "Open settings" replaces the hash and sends a `hashchange` event, so the same code path opens the view and selects the group.

### D5. Advanced parameters

The settings schema has no flag for basic and advanced fields. The Detection group has the most fields, and the detector parameters are for tuning. They go in a native `<details>` element that is closed at each mount. The open state is not stored.

## Risks

- A user who knows the old long page must find the group. The help text of each group and the user guide page `use/settings.md` list the sections.
- The e2e tests that open a section need one more step. The helper `openSettings(page, group)` in `web/e2e/settingsNav.ts` does it.
