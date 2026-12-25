### Security

- One device in the network can no longer use up all connections of the station. Before, 1024 open connections locked out also the browser of the owner. The station now accepts at most 64 connections from one device, and 512 from the network (NFR-REL-016, `connection-limits`).

### Fixed

- The station now ends the connection of a tablet that left the Wi-Fi after 60 seconds. Before, the client list could show it for 15 minutes (NFR-REL-016, `connection-limits`).
