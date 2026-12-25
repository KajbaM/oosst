## 1. Less work for the preview

- [x] 1.1 Send the MJPEG frame of the camera to each client that shares the capture, with a test
- [x] 1.2 Send each frame at most once to a client
- [x] 1.3 Wake the vision thread with each frame
- [x] 1.4 Wait for the time of the next preview frame
- [x] 1.5 Count the frames that a slow client does not get, with a test
- [x] 1.6 Wake the threads at the end of the capture
- [x] 1.7 Measure on a Raspberry Pi 4 before and after
