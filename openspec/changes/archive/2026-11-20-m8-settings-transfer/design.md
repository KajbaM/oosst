# Design

## Context

The app settings layer is in `AppSettingsStore` (`oosst.settings.v1` file). `apply` validates a merge patch with the core schema and writes atomically. The custom and imported presets are rows of `mode_preset`; `presets::checked` runs the core parser and validator. The equipment profiles are rows of `equipment` with `EquipmentPatch::validate`. `access::settings_patch_allowed(role, patch)` gives the role limit of each settings key.

## Decisions

1. **One station endpoint for each direction.** The station validates and applies, because it owns the three stores and the role check. Alternative: the browser calls the existing routes one by one. Rejected: a failure in the middle leaves a part applied, and FR-SET-011 asks for a validated file.
2. **File format.** `{"schema": "oosst.settings_export.v1", "core_version", "exported_utc", "settings": <app layer>, "presets": [<preset document>], "equipment": [<profile fields>]?}`. `equipment` is present only with `?equipment=true`. Built-in presets are not in the file. Profile ids and timestamps are not in the file; the name identifies a profile.
3. **Validate all, then apply.** The import collects every problem: an unknown `schema`, the settings (`Settings::default().apply_patch(settings)`), each preset (`presets::checked`), each profile (`validate(true)`). Any problem gives 400 `invalid_args` with `details.problems` and changes nothing. The role check uses the RFC 7386 difference between the current app layer and the file; a refused key gives 403 `forbidden`.
4. **Apply order.** Settings first (`AppSettingsStore::apply` with the difference and the current equipment layer, the same atomic write), then each preset and each profile through the library writer. The settings file and the library are two stores, and the writer has no multi-row transaction for presets and profiles. The import validates everything before the first write, so only an I/O error can stop a later write. The answer then has the error, the rows written before stay, and the station logs it (A10).
5. **No duplicates.** A preset is skipped when a stored custom or imported preset has the same document. A profile is skipped when a stored profile has the same name and the same fields. A profile with the same name and other fields is added with the name `<name> (imported)`.
6. **Dry run.** `?dry_run=true` runs the validation and the role check and answers `{"changed_keys": [...], "presets": {"add", "skip"}, "equipment": {"add", "skip"}}` with no write. The page calls it before the confirmation.
7. **Access.** Export: R (any paired role), like `GET /api/v1/settings/app`. Import: C (coach and owner); the key limits of decision 3 apply on top.

## Risks / Trade-offs

- The app settings layer includes the network settings. An import from another computer can change the bind address. The owner-only key rule covers it; the summary lists the changed keys before the confirmation.
