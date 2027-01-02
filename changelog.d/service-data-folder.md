### Fixed

- Linux and Raspberry Pi: the service starts also when its data folder `/var/lib/oosst` is missing, for example after you deleted all data. It makes the folder again. Before, the service stopped and started each 5 s, and a new install did not help (NFR-INST-007).
