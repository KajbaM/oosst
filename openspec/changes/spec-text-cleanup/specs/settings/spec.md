## MODIFIED Requirements

### Requirement: FR-SET-008 Network page (LAN, URL/QR, pairing, clients, revoke, HTTPS)
Settings SHALL have a Network page for the owner only. The page SHALL show the LAN access and mDNS toggles, the URLs with a QR code and its address selection, the pairing, and the paired clients with Revoke. The page SHALL show no HTTPS control until FR-NET-007 is implemented.

Priority: M (Must) · Milestone: M7 · Ref: 17 §2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Page content for the owner
- **WHEN** the owner opens Settings → Network
- **THEN** the page shows the LAN access toggle, the mDNS toggle, the URLs with a QR code, the QR code address selection, "Add device" with a role choice, and the paired clients with role, last seen, latency and Revoke

#### Scenario: URLs in rank order
- **WHEN** LAN access is on and the station has the Wi-Fi address `192.168.100.9` with the default route and the `docker0` address `172.17.0.1`
- **THEN** `GET /api/v1/network` lists `http://192.168.100.9:<port>/` before `http://172.17.0.1:<port>/`, and each entry of `addresses` names its interface and its kind

#### Scenario: Owner selects the QR code address
- **WHEN** the owner selects `http://192.168.100.9:<port>/` in "QR code address"
- **THEN** the station stores `network.qr_host` `192.168.100.9` without a restart, and the URL QR code and the next pairing QR code use that address

#### Scenario: Automatic QR code address
- **WHEN** the owner selects "Automatic"
- **THEN** the station stores `network.qr_host` `null`, and the QR codes use the first URL of the rank order

#### Scenario: Selected address not available
- **WHEN** `network.qr_host` names a host that the station does not have now
- **THEN** `GET /api/v1/network` has `qr_host_available` false, the QR codes use the first URL of the rank order, and the page shows a note with the stored host

#### Scenario: Invalid QR host value
- **WHEN** a settings update sets `network.qr_host` to a value that is not an IPv4 address or a valid host name, or that has a port
- **THEN** the station refuses the update with a validation error, and the stored value does not change

#### Scenario: Pairing from the page
- **WHEN** the owner presses "Add device" and chooses `viewer`
- **THEN** the page shows the PIN, the QR code and the remaining time, and it closes the pairing panel when a client pairs or the time ends

#### Scenario: Page for other roles
- **WHEN** a `coach` or `viewer` client opens Settings
- **THEN** the Network section is not shown

#### Scenario: HTTPS control
- **WHEN** FR-NET-007 is not implemented
- **THEN** the page shows no HTTPS control, because no control may exist without a working backend (A11)

### Requirement: FR-SET-007 Profiles, targets and presets management pages
Settings SHALL have management pages for profiles (shooters and equipment), presets and targets. The built-in presets and targets SHALL be read-only, with copy and export. The user SHALL edit and delete the custom presets and targets, and SHALL import a preset.

Priority: M (Must) · Milestone: M7–M8 · Ref: 13 §7.4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Profiles pages
- **WHEN** the user opens Settings → Profiles
- **THEN** the user can create, edit and archive shooters, and create, edit and select equipment profiles

#### Scenario: Presets page
- **WHEN** the user opens Settings → Presets
- **THEN** the page lists the built-in presets as read-only and the custom presets as editable, with copy, edit, delete, import and export

#### Scenario: Targets page
- **WHEN** the user opens Settings → Targets
- **THEN** the page lists the built-in targets as read-only with a rendered preview and Copy and Export, and the custom targets with Edit and Delete (FR-SCO-008)

## RENAMED Requirements

- FROM: `### Requirement: FR-SET-002 Camera page with dynamic controls (slider + number +…`
- TO: `### Requirement: FR-SET-002 Camera page with dynamic controls`

- FROM: `### Requirement: FR-SET-010 About and diagnostics (versions, licences, log level, bundle, latency…`
- TO: `### Requirement: FR-SET-010 About and diagnostics`
