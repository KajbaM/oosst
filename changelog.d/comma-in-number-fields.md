### Fixed

- Number fields (NFR-USA-011, `comma-in-number-fields`): a decimal comma is correct. Before, Chrome, Edge and Safari with English texts dropped the comma without a message, so `4,5` gave 45. Firefox refused the text.
