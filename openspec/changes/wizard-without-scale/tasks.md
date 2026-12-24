## 1. Wizard without a scale

- [x] 1.1 Core: the wizard knows a missing scale and refuses to skip the scale lock, with a test
- [x] 1.2 Station: samples without a scale go to the wizard, and the accept of the scale lock creates the camera calibration, with tests
- [x] 1.3 Station: discard the session of a wizard that stops without a scale, and refuse single steps that need the scale
- [x] 1.4 UI: "Skip step" is not active at a necessary scale lock, with a unit test and an e2e test
- [x] 1.5 The swap dialog offers the scale lock when the camera has no scale for the new target, with a station test
- [x] 1.6 Test on a Raspberry Pi 4 with a real camera without a calibration: the wizard starts without a scale, the device check measures 98 of 100 fps, the camera comes back after a USB disconnect of 5.5 s, and a stopped wizard leaves no session
