## Why

Each view of the UI had its own code for a read over REST: a flag against a late answer, a loading state, an error state and a timer. The copies were not equal. The Network settings kept the error of one failed poll until the user left the page. The device list, the network clients and other polls sent the next request on a timer, so a slow station got many reads at the same time.

## What Changes

- One hook, `useLoad`, reads the data of a view. One read runs at a time, and a new read aborts the read before it.
- The first 10 views use it: Network, Devices, Data, Presets, Targets, Shooters, Equipment, Station, About and Progress.
- The error of a failed poll ends with the next good answer.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-usability`: NFR-USA-009 is new.

## Impact

- `web/src/useLoad.ts` is new. The 10 views have fewer lines. No change of the API.
