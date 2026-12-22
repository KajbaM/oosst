### Added

- Lane of a Raspberry Pi station before its first start (NFR-INST-010, `raspberry-pi-station`): the first start of the service reads the lane number and the lane name from `oosst-firstboot.toml` on the boot partition (`oosst-station --headless --firstboot <FILE.toml>`). A file with an error does not stop the station, and the diagnostics show the result in `station.first_boot`.
