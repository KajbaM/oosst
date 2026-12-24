## Decisions

1. **Only a low rate shows the advice.** The estimate alone is no reason for a warning: the mode picker shows it already (FR-CAP-002).
2. **No limit for MJPEG.** The station knows the MJPEG frame size only as an estimate, so the statement could be wrong.
3. **The station decides at the open of the camera**, because it reads the link speed and the mode list at this point. No new device access is necessary.
4. **On Windows, no mode is suggested.** The mode list needs a second open of the device. The advice then names MJPG or a lower frame rate.
