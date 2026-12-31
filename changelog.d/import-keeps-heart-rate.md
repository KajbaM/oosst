### Fixed

- Import of a session file (FR-DATA-005, `import-keeps-heart-rate`): "Replace" keeps the stored heart rate and respiration data when the file has none. Before, it deleted them without a message, because a normal export leaves these data out. An unchanged file of such a session is now "identical".
