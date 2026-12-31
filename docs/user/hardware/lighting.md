# Lighting

Good light on the target gives a clean trace. Bad light gives jumps and breaks.

## Rules

- Light the target evenly and diffusely, with 500 lux or more. There must be no glare and no shadow across the black area.
- Use flicker-free (DC) LED lights. With a short exposure, mains-driven lights make the image brightness change from frame to frame.
- OOSST checks the light for flicker. When the brightness changes by 2 % or more at 100 Hz or 120 Hz, the camera settings and the readiness checklist show "The light flickers at … Hz". Then change the light, or set the camera control **Power Line Frequency** to your mains frequency (50 Hz or 60 Hz). You can change the 2 % limit in Settings → **Station** → **Status bar warnings** (**Warn when the light flickers by more than (%)**). Turn on **Advanced mode** first. See [Simple and advanced mode](../use/settings.md#simple-and-advanced-mode). OOSST cannot see the flicker of a light whose frequency is near a multiple of the frame rate, for example a 120 Hz light at 60 fps.
- Keep other dark, round objects out of the camera image.
- Optional: an infrared (850 nm) light on the target and an infrared-pass filter on the lens make the tracking independent of the room light.

## Print the target for the camera

- Print with laser toner (carbon black) on matte white paper. Many inkjet inks are nearly invisible to monochrome cameras.
- Use the style **Plain black disc** of the **Target print** tool: no ring lines or numbers inside the black area. The score does not change, because OOSST calculates it from the geometry.

## Next

- [Target and distance](target-and-distance.md)
