### Fixed

- Live view after a shot (FR-TRK-002): when the camera lost the target directly after the follow-through, the browser did not get this loss. The browser then kept the old trace, and the trace of the next shot was not visible. The station now reports each loss of the target.
- Start of a trace (FR-TRK-002): a single wrong detection before the aim no longer starts the trace of the next shot.
