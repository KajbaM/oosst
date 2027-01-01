### Fixed

- Import of a session file (FR-DATA-005, `import-damaged-header`): a file with a damaged header, or with a shot number, a phase number or a control time that is not possible, now gives a clear refusal. Before, the import or a later read of the session gave an internal error.
