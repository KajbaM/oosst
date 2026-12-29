# Design

## The hub owns the shooter

The hub finds the shooter by name in its library or creates one, and sends `shooter: {id, name}` to the lane. The lane uses the shooter with this id or creates it. A shooter that the lane has keeps its fields on the lane (`session-details` gives the session the name of the hub). The import of a collected session (FR-HUB-007) adds a shooter by its id, so the session finds the shooter of the hub.

A name only is not sufficient: each station would create its own id, and the hub would get one shooter for each lane.

A station does not join its own shooter of the same name with the shooter of the hub: two persons can have the same name, and a wrong join mixes their results.

## Two shooters of one name on the hub

The hub gets such a pair when two stations each had a local shooter. The hub uses the shooter with the newest session. The user can select no id in a name field, and a question for each lane would slow the start of a match.

## A refused setup

The station checks the shooter first and creates it as the last step. A refused setup creates no shooter (FR-SES-001).

## The value of the field

The field shows the shooter of the last session of the lane. A typed name belongs to the session that the lane had at that time, so it ends when the lane gets a new session. The browser stores no names.
