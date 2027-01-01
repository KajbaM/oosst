### Fixed

- A slow disk or SD card loses no shot (NFR-REL-023). Before, a disk that did not answer for some seconds could lose the next shots, and after 10 s it stopped the recording. Now OOSST records for up to 2 minutes without the disk and then stores all shots. A message tells that the disk is slow. OOSST also waits longer when another program locks the library.
