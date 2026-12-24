### Fixed

- Settings after a power cut (NFR-REL-009, `settings-survive-power-cut`): the station stores the settings files on the disk before it replaces the former files, so a power cut does not leave an empty file.
- A damaged camera settings file does not block the station. Before, each save failed and the equipment profile did not apply, until a person deleted the file. Now the default settings apply, and the next save keeps the damaged file as `station-settings.v1.damaged.json`.
