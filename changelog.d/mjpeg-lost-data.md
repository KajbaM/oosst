### Fixed

- The station refuses an MJPEG camera frame that lost a part of its image data on the way from the camera. Before, it accepted most of these frames, and some of them gave a wrong aim point. Settings → **Camera** counts the refused frames as "Decode errors".
