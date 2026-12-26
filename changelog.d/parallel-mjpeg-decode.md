### Changed

- A camera with large frames loses no frames on a computer with a slow processor. The station decodes MJPEG frames on more than one processor when one is too slow, for example 1920×1080 at 60 fps on a Raspberry Pi 4. The **Diagnostics** view shows the number of helper threads.
