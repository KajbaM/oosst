## ADDED Requirements

### Requirement: FR-SEN-029 Data of a watch app over Bluetooth
The station SHALL offer a Bluetooth service to which a paired watch app writes packets of 20 bytes with a sequence number and the watch time. It SHALL store heart rate, beat intervals and respiration rate as streams, SHALL count lost and refused packets, and SHALL advertise the service only while the owner has the watch input on.

Priority: C (Could) · Milestone: M13 · Ref: 18 §4 · Origin: project owner request, 2026-12-24

#### Scenario: Beat packet
- **WHEN** the paired watch writes version 1, type 2, sequence 7, time 61 000 ms and the intervals 812, 805, 0, 0, 0, 0
- **THEN** the station stores two `hr.rr.v1` records with 812.0 ms and 805.0 ms

#### Scenario: Status packet without respiration
- **WHEN** a status packet has the heart rate 71 and the respiration rate 0
- **THEN** the station stores a heart rate of 71 and no respiration record

#### Scenario: Lost packets
- **WHEN** the packets with the sequence numbers 7, 8 and 11 arrive
- **THEN** the counter of lost packets is 2, and a new chain of beats starts at the packet 11

#### Scenario: Adapter without the peripheral role
- **WHEN** the Bluetooth adapter cannot be a peripheral
- **THEN** the UI tells this, and the watch input stays off

### Requirement: FR-SEN-030 Pairing of a watch app
The station SHALL accept data only from a watch that the owner paired. The app SHALL show a code of 6 digits, and the owner SHALL type it into the station. The station SHALL store only a hash of the token of the watch. The owner SHALL be able to forget the watch.

Priority: C (Could) · Milestone: M13 · Ref: 18 §4, 17 §2 · Origin: project owner request, 2026-12-24

#### Scenario: Wrong code
- **WHEN** the owner types a wrong code three times
- **THEN** the station ends the pairing and does not store the watch

#### Scenario: Watch of another person
- **WHEN** a watch with another token writes 10 packets
- **THEN** no sample is stored, and the counter of refused packets is 10

### Requirement: FR-SEN-031 Watch app without phone and internet
The watch app SHALL send heart rate, beat intervals and respiration rate to the paired station over Bluetooth only. It SHALL ask the user before the first transmission, SHALL show the state of the connection, SHALL store no health data, and SHALL send nothing after the user stops it.

Priority: C (Could) · Milestone: M13 · Ref: 18 §4 · Origin: project owner request, 2026-12-24

#### Scenario: Permissions
- **WHEN** a test reads the manifest of the app
- **THEN** it has the permissions for sensors and Bluetooth, and no permission for communications, position or the user profile

#### Scenario: Station not in range
- **WHEN** the connection is lost for 60 s
- **THEN** the app shows "not connected", keeps no older data and sends only new data after the reconnect

### Requirement: FR-SEN-032 Heart and respiration data from a FIT file
The owner SHALL be able to import heart rate, beat intervals and respiration rate from a FIT file into a stored session. The station SHALL align them by UTC, SHALL mark the clock quality `coarse` and SHALL let the owner move them on the time axis. It SHALL read no position and SHALL NOT keep the file.

Priority: C (Could) · Milestone: M13 · Ref: 18 §3, §4 · Origin: project owner request, 2026-12-24

#### Scenario: File of the session time
- **WHEN** a session from 18:00:00 to 18:40:00 UTC gets a FIT file from 17:55:00 to 18:45:00 UTC with one heart rate each second
- **THEN** the session gets 2401 heart rate records from its own time span, and each shot gets `hr.bpm_at_shot`

#### Scenario: File of another day
- **WHEN** the times of the file do not overlap the session
- **THEN** the station refuses the import, and the message has both time spans

#### Scenario: No consent
- **WHEN** the shooter of the session gave no consent (NFR-SEC-007)
- **THEN** the station refuses the import
