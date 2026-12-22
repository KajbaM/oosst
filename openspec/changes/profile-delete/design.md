# Design: profile-delete

## Decisions

- **Only an unused profile goes.** A delete with its sessions would remove training data. A delete that clears the link would change stored sessions silently. So the station refuses, and the user archives the shooter.
- **A calibration version keeps its equipment.** A version is immutable, and a database trigger refuses its delete (docs/10 §8). An empty calibration profile has no data, so it goes with its equipment.
- **A session without an equipment id counts for the default profile.** The default profile is the first one created. A delete of this profile would give such a session a different equipment.
- **The current profile and the only profile stay.** The station always needs one current profile for its settings.
- **One transaction on the writer thread.** The count and the delete are in one transaction, so no session save comes between them. The delete of an equipment profile also holds the lock of the settings layers, so the profile cannot become current during the delete.

## Not in this change

- Archive of an equipment profile. It needs a new column, and nobody has asked for it.
- `POST`, `PATCH` and `DELETE` for calibration profiles. They stay planned routes.
