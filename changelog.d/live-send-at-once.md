### Fixed

- Late live samples (NFR-LAT-002, FR-DET-009, `live-send-at-once`): the station sends each live message at once. Before, one or two samples per second came 20 to 40 ms late at the browser.
- The last sample before a tracking loss reaches the live view one frame after its capture, and not up to 100 ms later.
