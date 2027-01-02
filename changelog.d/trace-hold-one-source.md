### Fixed

- The setting `trace.outside_hold_ms` (Settings → Trace, "Outside canvas") had two stored values (FR-SET-001). The session used only the value of the field "Time off the target before the next shot (s)". The export of the settings did not contain this value, and an import or `PATCH /api/v1/settings/app` had no effect on it. Now the settings document has the only value, and a change applies to the running session. The station moves the value of an older version at the first start.
