# Settings

## What it is

The **Settings** view has the settings of the station. The settings are in seven groups. The list at the left shows the groups. Click a group to show its settings. On a narrow screen, the list is a row above the settings.

| Group | Settings |
|---|---|
| **Camera** | The camera, its mode and its controls, the camera preview, the **Devices** cards, and the [sensors](sensors.md) |
| **Detection** | How OOSST finds the target in the camera image and how it follows the aim, **Find target**, **Lock scale** and the zero. This group shows only in the advanced mode. |
| **Calibration** | The calibration wizard, **Find target**, **Lock scale** and the zero, the orientation, the calibration profiles and versions, and the [correction of the zero from the holes](../setup/calibration.md#automatic-correction-in-live-fire) |
| **Sound** | The microphone, the level meter, the threshold, the refractory time and **Teach your shots** |
| **Scoring and display** | The score display (decimal or integer), the metrics, the analysis values of History, the trace and its recording |
| **Library** | The shooters, the equipment profiles, the targets and the session presets |
| **Station** | The session defaults, the lane and the quick tags of the coach, the data storage, the limits of the [status bar](live-view.md#the-status-bar), the network, the [data and the settings file](exports.md#settings-and-backups) |

The groups **Camera**, **Detection** and **Calibration** show the camera preview: at the right on a wide screen, and at the top on a small screen. When you change the group, the preview continues. Under the preview, the **Camera** group shows only the frame counters and, in the advanced mode, the preview limits. The groups **Detection** and **Calibration** also show **Find target**, the result of the target detection, **Lock scale** and the zero (**Zero X (mm)**, **Zero Y (mm)**). The threshold shows only in the advanced mode.

## Simple and advanced mode

OOSST has a simple mode and an advanced mode. The simple mode is the default. It shows only the settings that most shooters need. The advanced mode shows all settings.

- To change the mode, use the switch **Advanced mode** at the top right of each settings group. The switch is also in the **Diagnostics** view, in the **Tools** view and in **Display options** of the Live view.
- Each browser keeps its own mode. A change of the mode on this browser does not change the mode of a tablet or of the coach's computer.
- The simple mode also hides the technical parts: the details of the camera controls, the debug view and the detection methods of **Detection**, the gate switches of **Sound** and the simulator controls.
- The simple mode does not show the group **Detection**, because all its settings are advanced settings. **Find target**, **Lock scale** and the zero are also in the group **Calibration**.
- A hidden setting still applies. When hidden settings are not at their default value, the group shows **Advanced settings changed:** and their number. Click **Show advanced settings** to see them. This turns on the advanced mode.

## Change a setting

All settings fields have the same form. Under each field, a hint shows the default value and the permitted range, for example "Default 7. Range 0 to 50." A field with a list of values shows only the default, for example "Default Target card."

When a value is not the default, a line under the field shows where the value comes from: **Source: app settings** or **Source: equipment profile** and the name of the profile. A field with the default value shows no such line.

Some values of **Detection** are a part of the camera image: **Jump tolerance**, **Minimum radius**, **Maximum radius** and **Inlier tolerance**. These fields show the unit **% of image width** next to the value. Under the field, a line shows the value in pixels of the active camera mode, for example "38.4 px in the active camera mode (1280 px wide)". To enter these values in pixels, click **Use px** next to the unit. Click **Use %** to go back. When no camera mode is active, the field shows only the unit. When you change the camera mode, these values stay correct, so you do not set them again. These four fields show only in the advanced mode.

A change applies at once. There is no **Apply** button.

- In a number or text field, type the value, then press Tab or Enter, or click outside the field. The value applies when you leave the field.
- A list or a checkbox applies the value when you select it.
- When a value is not permitted, the field shows the problem. OOSST does not send the value, and the setting keeps its last value. Correct the value and leave the field again.
- Each group of settings has one **Reset to defaults** button. It sets all the settings of that group to their default values.

**Theme** in the top bar selects the dark or the light colours for this browser. If OOSST has more than one language, the top bar also has **Language**.

Buttons that start an action stay, for example **Start preview**, **Find target**, **Lock scale** and **Start capture**.

## Make a shooter or an equipment profile

1. Go to Settings → **Library**.
2. Click **New shooter** or **New equipment profile**.
3. Fill in the form. For equipment, select the **Gun type**. It tells OOSST if a live shot is an air shot or a cartridge shot.
4. Save the form.

The calibration and the taught shots belong to the equipment profile. Make one profile for each gun.

## Make your own target

1. Go to Settings → **Library** → **Targets**.
2. Click **Copy** on a target that is similar.
3. Change the values and save the target.

**Export** saves a target as a file. **Import target file** adds a target from a file.

## Delete all sessions

1. Go to Settings → **Station** → **Data**.
2. Click **Delete all sessions**.
3. Type `DELETE` and confirm. OOSST makes a backup of the library first.

## Delete a backup

Each backup is a complete copy of your sessions. OOSST deletes old automatic backups. It keeps the other backups until you delete them. The kind **BEFORE UPDATE** is the copy that OOSST made before an update.

1. Go to Settings → **Station** → **Data**. The page shows the free space of the disk.
2. In the row of the backup, click **Delete**.
3. Click **Delete** again to confirm. You cannot undo this.

## Delete a shooter or an equipment profile

1. Go to Settings → **Library**.
2. Click **Delete** in the row of the shooter or of the equipment profile.
3. Click **Delete shooter** or **Delete equipment profile** to confirm. You cannot undo this.

OOSST keeps a shooter or an equipment profile that is in use, and shows the reason:

- A shooter with sessions stays. Click **Archive** to hide the shooter.
- An equipment profile with sessions or calibration versions stays.
- The current equipment profile stays. Click **Make current** in the row of a different profile first.

## How to use it

- Use the keyboard: press Tab until a group has the focus, then press the arrow keys, Home or End to change the group.
- This browser remembers the last group. The next time you open Settings, it shows that group.
- The address of the page shows the group, for example `#settings/sound`. Open such an address to go to that group.
- **Open settings** in the readiness list of the top bar, or in the red line of the Live view, goes to the group that fixes the item. For example, a calibration item opens **Calibration**.
- A coach does not see the camera selection, the calibration wizard, the network, the lane, the data storage or the data. A coach also cannot teach shots. Only the owner of the station can do this.

## Related pages

- [Set up the camera and the microphone](../setup/camera-and-microphone.md)
- [Calibrate the camera to the target](../setup/calibration.md)
- [Modes and presets](modes-and-presets.md)
- [Metrics reference](metrics-reference.md)
