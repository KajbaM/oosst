## Why

After a shot, the aim must leave the target for 1.5 s before the station accepts the next shot (FR-TRK-002). The Live view told this with "WAITING FOR CANVAS EXIT", which a shooter does not understand. The user documentation did not tell this rule. A new user thus sees that OOSST does not count the second shot and does not know why.

## What Changes

- The trace state below the live target tells what the next shot needs.
- The list Rejected shots shows the reason as a text, for example "Not aiming", not the code `not_aiming`.
- The field in Settings has a name that tells its effect.
- The user documentation tells the rule in "The Live view" and in "Troubleshooting".

## Capabilities

### Modified Capabilities
- `live-view`: text of the trace state and of a rejected shot (FR-LIVE-011, new requirement).
- `sessions`, `analysis-parity`: the reason text in one scenario each.

## Impact

- Web: texts only. User documentation.
