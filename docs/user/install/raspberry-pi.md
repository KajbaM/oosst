# Install OOSST on a Raspberry Pi

A Raspberry Pi can be the OOSST station of a lane.

> We tested the Raspberry Pi station on a Raspberry Pi 4 (4 GB) with a USB 3 camera. Tracking in 1280×720 works well. In a load test without a camera, 1920×1080 MJPEG at 60 frames per second also lost no frame. For a larger or faster mode, look at **Pipeline drops** in the [Diagnostics view](../use/diagnostics.md): it must stay 0. If it does not, select a mode with fewer pixels.

> The ready image is new in 0.9.0. We tested it only in a virtual machine, not on a Raspberry Pi yet. If it does not start, use the package, and [tell us](../faq.md#i-found-a-bug-what-do-i-do).

There are three ways to install OOSST on a Raspberry Pi:

- [The ready image](#the-ready-image): for a Raspberry Pi without a screen. This is the easiest way.
- [The package on a desktop](#the-package-on-a-desktop): for a Raspberry Pi with a screen.
- [The package without a screen](#the-package-without-a-screen): for a Raspberry Pi that already has Raspberry Pi OS Lite.

## Before you start

- A Raspberry Pi 4 with 4 GB or more, or a Raspberry Pi 5.
- A fan or a case that cools the Raspberry Pi.
- The power supply of the Raspberry Pi.
- A microSD card with 16 GB or more.
- A USB camera and a USB microphone (or a camera with a microphone). See [Camera](../hardware/camera.md) and [Microphone](../hardware/microphone.md).

## The ready image

The image has Raspberry Pi OS and OOSST. You use OOSST from a phone, a tablet or a computer on the same network. The image has no password: you set the user and the network when you write the microSD card.

You need [Raspberry Pi Imager](https://www.raspberrypi.com/software/) 2.0.11 or newer.

1. Download `oosst-<version>-rpi-arm64.rpi-imager-manifest` from the releases page of the project.
2. Open Raspberry Pi Imager. Open **App Options** → **Content Repository**, select **Use custom file** and choose the downloaded file.
   The list of operating systems then shows **OOSST station**.
3. Select your Raspberry Pi, **OOSST station** and the microSD card.
4. In the customisation, set the host name and the Wi-Fi network with its country. With an Ethernet cable, you do not need Wi-Fi. In these steps, the host name is `range-pi`.
5. Optional: set a user and turn on SSH. You need them only for updates and for repairs.
6. Write the microSD card.
7. Optional: [set the lane](#set-the-lane-before-the-first-start).
8. Put the microSD card into the Raspberry Pi and connect the power supply. The first start takes about 2 minutes.
9. Within 30 minutes, open `http://range-pi.local:8080/` on your phone, tablet or computer.
   OOSST shows **Set up this station**.
10. Enter a name for the device, and select **Continue as the owner**.

Do not open the `.img.xz` file directly in Raspberry Pi Imager: Imager then does not show the customisation, and the Raspberry Pi has no Wi-Fi network.

## The package on a desktop

You need Raspberry Pi OS 12 or newer (64-bit) with desktop on the microSD card, and a screen, a keyboard and a mouse.

1. Download `oosst_<version>_arm64.deb` from the releases page of the project.
2. Open a terminal in the download folder.
3. Install the package: `sudo apt install ./oosst_<version>_arm64.deb`.
4. Start **OOSST** from the application menu. The browser opens OOSST.

To use a tablet or a phone as the screen, pair it. See [Coach view on a tablet](../use/coach-view.md#pair-the-tablet).

## The package without a screen

You can use a Raspberry Pi without a screen, a keyboard and a mouse. Then OOSST runs as a service, and you use OOSST from a phone, a tablet or a computer on the same network.

You need Raspberry Pi OS 12 Lite or newer (64-bit) on the microSD card. In Raspberry Pi Imager, set the host name, the Wi-Fi network and SSH before you write the card. In these steps, the host name is `range-pi`.

1. Start the Raspberry Pi and connect to it with SSH: `ssh <user>@range-pi.local`.
2. Copy `oosst_<version>_arm64.deb` to the Raspberry Pi, for example with `scp`.
3. Install the package: `sudo apt install ./oosst_<version>_arm64.deb`.
4. Turn on and start the service: `sudo systemctl enable --now oosst`.
   The service starts OOSST now and at each start of the Raspberry Pi.
5. Within 30 minutes, open `http://range-pi.local:8080/` on your phone, tablet or computer.
   OOSST shows **Set up this station**.
6. Enter a name for the device, and select **Continue as the owner**.
   This device is now the owner of the station. It can change all settings and pair other devices.

## Set the lane before the first start

You can set the lane number and the lane name on the microSD card. Do this before the first start of OOSST:

1. Open the boot partition of the microSD card on your computer. Its name is `BOOT` on the ready image and `bootfs` on Raspberry Pi OS.
2. Open the file `oosst-firstboot.toml`, or make it, and write these lines:

   ```toml
   lane_number = 3
   lane_name = "Lane 3"
   ```

OOSST reads the file only at its first start. Later, change the lane in Settings → **Station**. If the file has an error, OOSST ignores the file and starts with lane 1.

## LAN access

The first start turns on LAN access and the station name on the network. You can turn LAN access off in Settings → **Station** → **Network**.

> Only the first device that selects **Continue as the owner** becomes the owner. After 30 minutes, or when an owner exists, other devices see the pairing page. The owner then pairs them with a PIN. See [Coach view on a tablet](../use/coach-view.md#pair-the-tablet).

If `range-pi.local` does not open, use the IP address of the Raspberry Pi, for example `http://192.168.1.20:8080/`. Your router shows the address.

## If you lose the owner device

Remove the owner and let a new device become the owner:

1. Connect to the Raspberry Pi with SSH.
2. Run: `sudo systemctl stop oosst && sudo -u oosst -H oosst-station reset-owner && sudo systemctl start oosst`.
   The command tells how many owner devices it removed.
3. Within 30 minutes, open `http://range-pi.local:8080/` on the new device.
   OOSST shows **Set up this station** again.
4. Select **Continue as the owner**.

## If the library is damaged

A power cut can damage the SD card. If `http://range-pi.local:8080/` does not open:

1. Connect to the Raspberry Pi with SSH.
2. Run `journalctl -u oosst -n 20`. The message tells if the library is damaged, and the time of the newest good backup.
3. Run: `sudo systemctl stop oosst && sudo -u oosst -H oosst-station restore-library && sudo systemctl start oosst`.
   The command tells which backup it used, and where the damaged library is.
4. If the command tells you to pair the devices again, open the page on your device and select **Continue as the owner**.

The sessions after the backup are only in the damaged library.

## If the clock is wrong

A Raspberry Pi has no clock that runs without power. It gets the time from the internet after each start. Without internet, it continues with the time of its last stop, and OOSST shows a banner about the clock. New sessions then get a wrong date.

Connect the Raspberry Pi to a network with internet. The clock is correct after some seconds, and the banner goes away. The dates of old sessions do not change.

Without internet, set the time after each start:

1. Connect to the Raspberry Pi with SSH.
2. Run `sudo date -s "2027-01-31 18:30"` with the current date and time.

## Where the service keeps your data

The service runs as the user `oosst`. Its settings and sessions are in `/var/lib/oosst`.

On a Raspberry Pi with a desktop, OOSST can also run without the service. Then the places are the same as on other Linux computers. See [Install OOSST on Linux](linux.md#where-oosst-keeps-your-data).

## Check

`oosst-station --version` in a terminal shows the version that you installed.

## Update

Your sessions and settings stay. At the first start, a new version can change the library. OOSST then makes a copy of the library first. The older version cannot open the changed library.

Do not write the ready image again: this deletes your sessions. Use the package `oosst_<version>_arm64.deb` for the update, also on the ready image.

1. End the session.
2. Make sure that the microSD card has free space for one more copy of the library: `df -h /` shows the free space.
3. Copy `oosst_<version>_arm64.deb` to the Raspberry Pi, for example with `scp`. You need the user and SSH that you set in Raspberry Pi Imager.
4. Install the package: `sudo apt install ./oosst_<version>_arm64.deb`. The service starts again by itself. Without the service, stop OOSST before this step and start it after this step.
5. Open the page of the station. With a large library, the first start can take more than 30 s.

Settings → **Station** → **Data** shows this copy with the kind **BEFORE UPDATE**. The version is in Diagnostics → **About**.

If you use a hub, update the hub and all lanes on the same day.

## Remove OOSST

Remove the package: `sudo apt remove oosst`. Your sessions and settings stay on the microSD card. The removal also stops and turns off the service.

## Next

- [Quick start](../quick-start.md)
