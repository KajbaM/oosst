### Fixed

- On a weak Wi-Fi signal, the camera preview shows a newer picture (NFR-LAT-002, `short-send-queue`). In a test with 2 Mbit/s, the picture was 2.5 s old and is now 0.8 s old. This applies to stations on Linux, for example a Raspberry Pi.
