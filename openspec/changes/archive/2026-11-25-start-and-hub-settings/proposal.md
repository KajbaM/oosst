# Proposal

## Why

The station read `station.port`, `station.open_browser`, `network.aim_replay_buffer_s` and `network.client_queue_max_mb` only from the schema defaults or its own constants (A3, A10): the settings coverage test listed them as gap keys.

## What Changes

- The station loads the stored app settings before it parses the command line: the stored port and browser choice are the start values; the CLI and `OOSST_PORT` win over them.
- `HubConfig::from_settings` takes the aim history and the client queue from the settings; the defaults come from the schema. The client queue bound changes live with `network.client_queue_max_mb`.
- The Station settings form shows the four keys; the coverage test drops their gap exemptions.

## Capabilities

### Modified Capabilities

- `settings`: FR-SET-001.

## Impact

Station `main.rs`, `hub.rs`, `hub_clients.rs`, `equipment_api.rs`, tests; web `settingFields.ts`, `i18n.ts`, `settingsCoverage.test.ts`.
