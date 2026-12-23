# Proposal: small-web-errors

## Why

Three web parts gave a wrong or a lost message. (1) When the station refused "Accept" in the target swap dialog, the next read of the step removed the error after 0.4 s or less. The user saw a button without effect. (2) The footer of a printed target had the UTC date, so a print shortly after midnight showed the day before. (3) After one failed read of a target, the Tools page stayed without a target until the user selected another discipline.

## What Changes

- The error of a command in the target swap dialog stays until the next command.
- The footer of a printed target has the local date.
- The Tools page reads a target again after 5 s, and then removes the error text.

## Capabilities

### Modified Capabilities

- `modes`: FR-MOD-008.
- `tools`: FR-TOOL-001.

## Impact

- `web`: `TargetSwapDialog.tsx`, `TargetPrintTool.tsx`, `ToolsView.tsx`.
