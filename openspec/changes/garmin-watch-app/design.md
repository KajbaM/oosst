## Data paths that we compared

| Path | Works? | Result |
|---|---|---|
| **A. Watch app writes to a GATT server on the station** | The Connect IQ BLE module has only the [central role](https://developer.garmin.com/connect-iq/api-docs/Toybox/BluetoothLowEnergy.html); a write has [20 bytes at most](https://developer.garmin.com/connect-iq/api-docs/Toybox/BluetoothLowEnergy/Characteristic.html). So the station must be the peripheral | **Recommended.** Direct, live, no phone, no internet |
| **B. Watch app writes to a small BLE board on USB** | The board is the peripheral and sends `oosst.sensor.v1` to the station | Fallback when the Bluetooth adapter of the PC has no peripheral role |
| **C. FIT file after the session** | The user copies the file from the watch or exports it | Fallback without an app. Not live |
| D. Phone app with the Garmin mobile SDK | `Communications.transmit` sends to a phone app | Rejected: two more apps, and a phone at the firing point |
| E. `makeWebRequest` through the phone to the station | Error −1001 asks for HTTPS. Users report that [Android needs a valid certificate and iOS is not constant](https://forums.garmin.com/developer/connect-iq/f/discussion/373385/web-request-http-vs-https), and a reply says that the HTTPS rule [is by design](https://forums.garmin.com/developer/connect-iq/f/discussion/307777/makewebrequest-still-broken-for-local-non-ssl-requests) | Rejected: the station has HTTP only, and a private address cannot have a public certificate |
| F. ANT+ or a generic ANT channel | The app can use [8-byte messages](https://developer.garmin.com/connect-iq/api-docs/Toybox/Ant/GenericChannel.html). A USB stick is necessary | Not now: the ANT+ certification ended in 2025, and we found no maintained Rust crate |

## Decisions

### 1. GATT server on the station
- Linux: `bluer` has the GATT server and the advertisement. `btleplug` has the central role only.
- Windows: `GattServiceProvider` of the `windows` crate, which the station already uses. The adapter must have the property [`IsPeripheralRoleSupported`](https://learn.microsoft.com/en-us/uwp/api/windows.devices.bluetooth.bluetoothadapter.isperipheralrolesupported). If it is false, the UI recommends path B.
- The station advertises only while "Watch app" is on.
- One service with one characteristic for writes and one for notifications to the watch. The UUIDs are random and are generated in task 2.2.

### 2. Packets of 20 bytes
Little-endian: `u8 version = 1, u8 type, u16 sequence, u32 watch time in ms, 12 bytes of data`.

| Type | Data |
|---|---|
| 1 pairing | 8 bytes of a random token, 4 bytes zero |
| 2 beats | up to 6 beat intervals as `u16` ms; 0 = no interval |
| 3 status | `u8` heart rate, `u8` respiration rate, `u8` battery in %, `u8` flags, 8 bytes zero. 0 = no value; 255 = no battery value |

- The app gets one block of sensor data each second, so it sends about 1 to 3 packets a second. It sends the next packet only after the answer for the previous one, because the API needs this.
- The watch time and the sequence number go into the clock model `arrival_envelope`. The quality is `coarse`. The heart cycle metric does not use a wrist sensor (FR-SEN-014).
- The station writes `hr.bpm.v1`, `hr.rr.v1` and `resp.rate.v1` with the source "device value".

### 3. Pairing
The app makes a random token and keeps it. It shows a code of 6 digits that it calculates from the token. The user types the code into the station. The station stores only the SHA-256 of the token, as for the paired clients. A packet of another watch gets no effect and is counted. The radio link itself is not encrypted, as the heart rate broadcast of the watch. The user documentation tells this.

### 4. Licence and distribution
- The project licence is AGPL-3.0-or-later. The [Connect IQ agreement](https://developer.garmin.com/downloads/connect-iq/sdks/agreement.html) does not name open-source licences, and it does not let us put the SDK on a server. So the repository has only our source code, and the CI does not build the app. This text is not legal advice.
- The agreement asks for the consent of the user and for a privacy policy when an app collects user data. It also says that no application may make a Garmin product a regulated medical product. The app has no medical text.
- The default is a manual installation: the user builds the `.prg` file and copies it to the watch. A store release needs a developer account and a decision of the owner (Q-SEN-9).

### 5. FIT import
- Messages: `hrv` (field `time`, in units of 1/1000 s) and `record` with `heart_rate` and `enhanced_respiration_rate` (units of 1/100 breaths/min). These names are in the [FIT profile](https://github.com/garmin/fit-python-sdk).
- The [licence of the FIT SDK](https://github.com/garmin/fit-python-sdk/blob/main/LICENSE.txt) (section 2 d) does not allow a distribution that puts the SDK under a licence with a duty to publish the source. This does not agree with the AGPL. So the station does not use the SDK of Garmin. The crate [`fitparser`](https://crates.io/crates/fitparser) 0.12.0 has the MIT licence; the owner must accept it, because its message table can come from the same profile (Q-SEN-10, not verified).
- The file has UTC times with a step of 1 s. The offset to the session comes from the wall clock. If the session has a live heart rate, the largest cross-correlation refines it. The user can move the data in History. The quality is `coarse`, so only the slow metrics get a value.
- A FIT file has the position of the user and other personal data. The station reads only the messages above and does not store the file.

## Risks
- The native broadcast can stop while the app runs, or the app can stop the connection to the phone. Task 1 measures it.
- The app keeps the optical sensor and the radio on. The battery time is not verified.
- A firmware update of the watch can change the behaviour.
