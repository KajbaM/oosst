### Fixed

- On a computer without a sound server, for example a Raspberry Pi without a screen, OOSST opens a USB microphone again after its cable was unplugged. Before, OOSST detected no shot until a restart (FR-CAP-008, `usb-device-return`).
- After you plug the camera in again, OOSST does not tell you to join the group `video` while Linux still sets the access rights.
