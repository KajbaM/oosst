# Tasks: settings-layout

## 1. Tests first (FR-SET-013)

- [x] 1.1 Add `web/src/settingsGroups.test.ts`: the group order, the hash parser, the arrow keys, Home and End, the readiness and banner groups, and the view setting `oosst.v1.view.settings.group` with an invalid value. Verify: `npm --prefix web test -- settingsGroups`.
- [x] 1.2 Add `web/e2e/settingsGroups.spec.ts`: the keyboard on the tab list, the hash and the stored group, a `#settings/<group>` link, the closed advanced parameters, and the phone layout. Verify: `npx playwright test settingsGroups`.
- [x] 1.3 Add `web/e2e/settingsNav.ts` (`openSettings`, `selectSettingsGroup`, `openAdvanced`). Change each e2e test that opens a Settings section to select its group. Make E2E-07, the settings coverage test and the accessibility test go through each group. Verify: the full e2e suite.

## 2. Implementation

- [x] 2.1 Add `web/src/settingsGroups.ts` (pure model) and `web/src/SettingsNav.tsx` with `SettingsNav.css` (tab list, `useSettingsGroup`).
- [x] 2.2 Show one group at a time in `web/src/CameraSettings.tsx`. Keep the preview band for the vision groups.
- [x] 2.3 Open the Settings view from a `#settings/<group>` hash and remove the hash when the user leaves the view (`web/src/App.tsx`). Make "Open settings" of the readiness list and the banners open the matching group.
- [x] 2.4 Put the detector parameters in a closed "Advanced parameters" part (`web/src/DetectionSettings.tsx`). Put the fields of a generic form in columns.
- [x] 2.5 Add the i18n messages (`settings.nav.*`, `detection.advanced`). Remove the messages that the old heading used.

## 3. Documentation

- [x] 3.1 Update `docs/design/13-ui-ux-specification.md` §1.1 (new view key) and §7 (groups).
- [x] 3.2 Add `docs/user/use/settings.md`, link it from `docs/user/index.md`, and point the Help link of the Settings view to it. Use the group names in the other user guide pages.
- [x] 3.3 Add a line to `CHANGELOG.md` under [Unreleased].

## 4. Checks

- [x] 4.1 `npm --prefix web test`, `cargo xtask web`, `openspec validate --all --strict`.
- [ ] 4.2 Full e2e suite `npm --prefix web run e2e`. Record each failure that is not caused by this change in the report (known flakes: `openspec/GAPS.md`).
