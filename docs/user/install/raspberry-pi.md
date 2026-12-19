# Install OOSST on a Raspberry Pi

You install the OOSST package on a Raspberry Pi with a desktop. Then OOSST opens in the browser of the Raspberry Pi.

> The Raspberry Pi station is new. The first release with the Raspberry Pi package is the release after 0.8.5. We did not measure the speed on a Raspberry Pi yet. A ready Raspberry Pi image without a desktop comes later.

## Before you start

- A Raspberry Pi 4 with 4 GB or more, or a Raspberry Pi 5.
- A fan or a case that cools the Raspberry Pi.
- The power supply of the Raspberry Pi.
- A microSD card with Raspberry Pi OS 12 (64-bit) with desktop.
- A USB camera and a USB microphone (or a camera with a microphone). See [Camera](../hardware/camera.md) and [Microphone](../hardware/microphone.md).
- A screen, a keyboard and a mouse for the first set-up.

## Steps

1. Download `oosst_<version>_arm64.deb` from the releases page of the project.
2. Open a terminal in the download folder.
3. Install the package: `sudo apt install ./oosst_<version>_arm64.deb`.
4. Start **OOSST** from the application menu. The browser opens OOSST.

To use a tablet or a phone as the screen, pair it. See [Coach view on a tablet](../use/coach-view.md#pair-the-tablet).

## Check

`oosst-station --version` in a terminal shows the version that you installed.

## Where OOSST keeps your data

The places are the same as on other Linux computers. See [Install OOSST on Linux](linux.md#where-oosst-keeps-your-data).

## Remove OOSST

Remove the package: `sudo apt remove oosst`. Your sessions and settings stay on the microSD card.

## Next

- [Quick start](../quick-start.md)
