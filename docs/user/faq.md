# Frequently asked questions

## Does OOSST work with a pistol and a rifle?

Yes. The operation is the same. Only the targets are different. You select the discipline and the target when you start a session.

## What kind of camera do I need?

A small USB camera with a high frame rate and a lens that you can focus at your training distance. See [Camera](hardware/camera.md).

## Is there a wireless camera that works?

We did not test wireless cameras, and we do not know a good one. OOSST processes the image on the computer. A wireless link with a high frame rate and a stable delay is difficult. There is no plan for a wireless camera now.

## Can I use an electronic trainer device instead of the camera?

No. Commercial trainer devices use closed protocols. OOSST uses its own camera, so you do not need such a device.

## How does OOSST know when I fire a shot?

From the sound. The microphone of the camera can be sufficient. A general microphone also hears neighbours, so on a range a contact (piezo) microphone on the gun works better. When you handle the gun, the sound of the action can also go above the threshold. Thus a shot counts only while the trace is on the target.

## Does it work with electronic scoring targets and paper targets?

Yes. The camera only needs to see a round black aiming area.

## Can I train at a shorter distance?

Yes, if your camera can focus at that distance. In the **Tools** view, **Reduced distance** calculates the target size for your distance, and **Target print** prints the reduced target.

## Does OOSST send my data to the internet?

No. OOSST works without internet and sends nothing. See [Safety and privacy](safety.md).

## Can I keep OOSST on a USB drive?

Yes. Put an empty file with the name `portable` next to the program. OOSST then keeps the settings and your sessions in the folder `data/` next to the program. See [Install OOSST on Linux](install/linux.md#keep-oosst-on-a-usb-drive-portable-use) or [Install OOSST on Windows](install/windows.md#keep-oosst-on-a-usb-drive-portable-use).

## How do I mount the camera on the gun?

You choose the mount. OOSST does not need a special mount, and each gun is different. The mount must be rigid. The camera must not move relative to the barrel. A small play in the mount becomes an aiming error, and the shots move after each shot or each handling. You can use a rail mount, a barrel clamp or a counterweight adapter. After you mount the camera, do the [calibration](setup/calibration.md). See also [Mount the camera](hardware/camera.md#mount-the-camera).

## What are the minimum computer requirements?

We do not know them yet. They depend on many things: the frame rate and the resolution of the camera mode, the image format of the camera, the number of connected tablets, and the other programs on the computer. We develop and test OOSST on a laptop with 4 cores.

If the **Diagnostics** view shows dropped frames, select a camera mode with a lower frame rate or a lower resolution. Tell us how OOSST works on your computer: open an issue with the computer model, the operating system and the camera mode. Your results help us to write the requirements.

## Can I use OOSST in my language?

The user guide: yes. Open it with **Help**, and let the browser translate the page.

The app: not yet. It has English texts only. OOSST tells the browser not to translate the app, because a translated page can show an old score. If you can help with a translation, see [Support OOSST](support.md).

## Why is OOSST free? Why do you not sell it?

I do not want to fight the commercial products on commercial terms. I want to give OOSST to the community. I believe in open source, and I believe that the beautiful sport of shooting needs all the help from the community that it can get.

OOSST stays free. If it helps your training, you can support the author with a donation. See [Support OOSST](support.md).

## I found a bug. What do I do?

Open an issue on GitHub: [github.com/KajbaM/oosst/issues](https://github.com/KajbaM/oosst/issues/new/choose). Then we can examine the problem. Select **Bug report** and write:

1. What you did, step by step.
2. What you saw, and what you expected.
3. The OOSST version (Diagnostics → **About**), the operating system, the camera and the microphone.
4. Optional: attach the file of **Download diagnostics bundle** from the **Diagnostics** view. The file has your settings, the names of the connected devices and the last messages of OOSST, but no shots and no traces. The messages can have folder names and network addresses. Read it before you attach it. If OOSST does not start, attach the [log file](use/diagnostics.md#the-log-file).
5. When OOSST does not find the target or loses it: [record the camera images](use/diagnostics.md#record-the-camera-images). The images show your room, and an issue is public. Do not attach them. Write in the issue that you have them.

Search the open issues first. If somebody reported the same problem, add your information to that issue.

If the problem is about security, do not open a public issue. Use the private report in the **Security** tab of the project on GitHub: [Report a vulnerability](https://github.com/KajbaM/oosst/security/advisories/new).
