## ADDED Requirements

### Requirement: FR-HUB-018 Share image of the results
The hub SHALL make an image of the ranking of an event for social media, with the name of the competition, the event, the day, and the places, names and totals. The image SHALL follow the selected scores. The hub SHALL NOT send the image, and SHALL tell the user that it has the names of the shooters.

Priority: C (Could) · Milestone: - · Ref: 13 §5.4, 13 §6.5 · Origin: change `hub-results-image`, 2026-12-29

#### Scenario: Save the image
- **WHEN** the user clicks "Share image" in the view Results, types a name and clicks "Save image" (`web/e2e/hub.spec.ts`)
- **THEN** the browser saves `results-<day>.png`

#### Scenario: Long list
- **WHEN** the event has more results than fit into the image (`web/src/hub/resultsImage.test.ts`)
- **THEN** the image shows the best results and the number of the other results

#### Scenario: More than one event
- **WHEN** the view has more than one event
- **THEN** the user selects the event of the image
