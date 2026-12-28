## Why

The comparison of the share image (FR-REP-011) has only the results that OOSST contains. A user wants to compare with other results, for example a national record or the championship of the club (issue #604).

## What Changes

- The user can import one file with results in the share dialog, and can remove it. The station keeps it in its library.
- The file has the same format as the file of the project. The dialog has a link to the newest file of the project, so the user can get new results without a new version of OOSST.
- OOSST itself makes no request to the internet (A14, NFR-SEC-002). The link opens a website in the browser of the user.

## Capabilities

### New Capabilities

None.

### Modified Capabilities
- `replay`: a new requirement for the import of comparison results (FR-REP-012).

## Impact

- Core: the check of a document, and the merge with the built-in results.
- Station: `GET`, `PUT` and `DELETE /api/v1/comparisons`, one row in `app_setting`. No migration.
- Web: `ComparisonFile.tsx` in the share dialog.
