### Fixed

- A device that is paired for more than one year (FR-NET-015, `pairing-cookie-renewal`): the live view opens again without a new pairing. Before, the browser deleted the token cookie after one year, the station refused the live stream, and the page tried to connect again for ever without a message.
