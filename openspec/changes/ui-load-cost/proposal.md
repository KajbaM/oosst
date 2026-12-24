## Why

The project owner asked for optimization (2026-12-24). A check of the station found that each load of the UI moves all files without compression and without a cache rule:

| File | Size | With gzip |
|---|---|---|
| WASM core | 1.5 MB | 0.49 MB |
| Script | 1.1 MB | 0.31 MB |
| Styles | 0.12 MB | 0.02 MB |

A reload moves the 2.7 MB again. The tablet of the coach and the phone of the shooter load the UI over the Wi-Fi of the range, on the same link as the live streams.

## What Changes

- The UI build writes a gzip file beside each script, style and WASM file.
- The station sends the gzip file to each client that reads gzip.
- A file with a hash in its name stays in the cache of the browser. For each other file, the browser asks the station, and the station answers with the status 304 when the file is the same.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-performance`: NFR-PERF-012 (new), the size of a UI load.

## Impact

- `oosst-station`: new module `web_assets.rs` with the code from `main.rs`. No new dependency.
- Web build: a small plugin in `vite.config.ts`.
- The executable is about 0.8 MB larger, because it has both forms of each file.
