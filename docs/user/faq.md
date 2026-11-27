# Frequently asked questions

## Does OOSST work with a pistol and a rifle?

Yes. The operation is the same; only the targets are different. You select the discipline and the target when you start a session.

## What kind of camera do I need?

A small USB camera with a high frame rate and a lens that you can focus at your training distance. See [Camera](hardware/camera.md).

## Is there a wireless camera that works?

We did not test wireless cameras, and we do not know a good one. OOSST processes the image on the computer, and a wireless link at a high frame rate with a stable delay is difficult. There is no plan for a wireless camera now.

## Can I use an electronic trainer device instead of the camera?

No. Commercial trainer devices use closed protocols. OOSST uses its own camera, so you do not need such a device.

## How does OOSST know when I fire a shot?

From the sound. The microphone of the camera can be sufficient. A general microphone also hears neighbours, so on a range a contact (piezo) microphone on the gun works better. The sound of the action when you handle the gun can also go above the threshold, so a shot counts only while the trace is on the target.

## Does it work with electronic scoring targets and paper targets?

Yes. The camera only needs to see a round black aiming area.

## Can I train at a shorter distance?

Yes, if your camera can focus at that distance. The Tools view has a reduced-distance calculator and prints a reduced target for your distance.

## Does OOSST send my data to the internet?

No. OOSST works without internet and sends nothing. See [Safety and privacy](safety.md).

## Can I keep OOSST on a USB drive?

Yes. Put an empty file with the name `portable` next to the program. OOSST then keeps the settings and your sessions in the folder `data/` next to the program. See [Install OOSST on Linux](install/linux.md#keep-oosst-on-a-usb-drive-portable-use).
