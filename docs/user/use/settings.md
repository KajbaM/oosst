# Settings

## What it is

The **Settings** view has the settings of the station. The settings are in seven groups. The list at the left shows the groups. Click a group to show its settings. On a narrow screen, the list is a row above the settings.

| Group | Settings |
|---|---|
| **Camera** | The camera, its mode and its controls, the camera preview, and the **Devices** cards |
| **Detection** | How OOSST finds the target in the camera image and how it follows the aim, **Find target**, **Lock scale** and the zero. **Advanced parameters** is closed until you open it. |
| **Calibration** | **Find target**, **Lock scale** and the zero, the calibration profiles and versions, the orientation and the calibration wizard |
| **Sound** | The microphone, the level meter, the threshold and the fire mode |
| **Scoring and display** | The metrics, the analysis values of History and the trace |
| **Library** | The shooters, the equipment profiles, the targets and the session presets |
| **Station** | The session defaults, the lane, the data storage, the status bar warnings, the network, the data and the settings file |

The groups **Camera**, **Detection** and **Calibration** show the camera preview at the top. When you change the group, the preview continues. Under the preview, the **Camera** group shows only the preview limits and the frame counters. The groups **Detection** and **Calibration** also show the threshold, **Find target**, the result of the target detection, **Lock scale** and the zero (**Zero X (mm)**, **Zero Y (mm)**).

## Change a setting

All settings fields have the same form. Under each field, a hint shows the default value and the permitted range, for example "Default 7. Range 0 to 50." A field with a list of values shows only the default, for example "Default Target card."

When a value is not the default, a line under the field shows where the value comes from: **Source: app settings** or **Source: equipment profile** and the name of the profile. A field with the default value shows no such line.

A change applies at once. There is no **Apply** button.

- In a number or text field, type the value, then press Tab or Enter, or click outside the field. The value applies when you leave the field.
- A list or a checkbox applies the value when you select it.
- When a value is not permitted, the field shows the problem. OOSST does not send the value, and the setting keeps its last value. Correct the value and leave the field again.
- Each group of settings has one **Reset to defaults** button. It sets all the settings of that group to their default values.

Buttons that start an action stay, for example **Start preview**, **Find target**, **Lock scale** and **Start capture**.

## How to use it

- Use the keyboard: press Tab until a group has the focus, then press the arrow keys, Home or End to change the group.
- This browser remembers the last group. The next time you open Settings, it shows that group.
- The address of the page shows the group, for example `#settings/sound`. Open such an address to go to that group.
- **Open settings** in the readiness list of the top bar, or in the red line of the Live view, goes to the group that fixes the item. For example, a calibration item opens **Calibration**.
- A coach does not see the camera selection, the network or the data. Only the owner of the station can change them.

## Related pages

- [Set up the camera and the microphone](../setup/camera-and-microphone.md)
- [Calibrate the camera to the target](../setup/calibration.md)
- [Modes and presets](modes-and-presets.md)
- [Metrics reference](metrics-reference.md)
