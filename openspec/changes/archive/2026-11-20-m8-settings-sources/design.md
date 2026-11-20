# Design

## Context

`AppSettingsStore` holds the app layer (`base`, a full `Settings`) and the equipment layer (an RFC 7386 patch of `equip` keys). `Settings::leaves()` lists every leaf key with its default. `GET /api/v1/settings/app` returns the effective settings.

## Decisions

1. **Core function.** `Settings::leaf_sources(app: &Settings, equipment: &Value) -> BTreeMap<String, SettingSource>`. A key is `equipment` when the equipment layer has a non-null value at the key. Else it is `app` when the app value differs from the default. Else it has no entry (default). The map is sorted (deterministic output). Alternative: the station stores which keys the user set. Rejected: a value equal to the default has the same effect, and the stored file is a full layer.
2. **API.** Both answers of `/api/v1/settings/app` get `sources` beside `settings`. No new route.
3. **Form.** Each field of `SettingsForm` shows a small source line under the hint: "Default", "App settings", or "Equipment profile: <name>" with the name of the current profile from `useEquipment`. The field has `data-source` for tests.

## Risks / Trade-offs

- An app value equal to the default shows "Default". This is correct for the effective value.
