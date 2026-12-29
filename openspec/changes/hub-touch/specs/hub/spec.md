## ADDED Requirements

### Requirement: FR-HUB-019 Range hub on a tablet and a phone
On a touch screen (`pointer: coarse`), each interactive control of the hub SHALL have a hit target of 44 px or more in width and height. The page SHALL have no horizontal scroll from a width of 390 px.

Priority: S (Should) · Milestone: - · Ref: 13 §5.4, 13 §11 · Origin: change `hub-touch`, 2026-12-29

#### Scenario: Tablet and phone
- **WHEN** the user opens the views Lanes, Results, History and Settings on a touch screen of 820×1180 px and of 390×844 px (`web/e2e/hub.spec.ts`)
- **THEN** each visible control is at least 44 × 44 px (a check box counts its label), and the page has no horizontal scroll
