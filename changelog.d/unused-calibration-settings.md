### Removed

- The settings `calibration.scale_ema_alpha` and `calibration.reference_px` (FR-SET-001). The first one had no effect, and the second one had no control. OOSST ignores them in a stored settings file and in an imported one, and writes this to the log.
