### Fixed

- Equipment profile (NFR-REL-022, `keep-usable-profile`): one value that the station does not accept does not stop the use of the profile. Before, the station started without the camera controls, the shot sounds and the calibrations of the profile, and only the log had a message. Now it uses all other values, and a banner names the refused setting.
