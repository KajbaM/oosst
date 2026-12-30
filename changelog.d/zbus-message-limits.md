### Security

- Linux: OOSST uses `zbus` 6.10.0. With older versions, one message of a different local program could use up the memory of a D-Bus service or end its connection (RUSTSEC-2026-0740, `zbus-message-limits`). OOSST uses D-Bus for the tray icon, the request to stay awake and the thread priority.
