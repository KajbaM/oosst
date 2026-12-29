# Design

## The shooter is not a field of the core patch

`SessionMetaPatch` of the core checks limits of text. The shooter is a row of the library, so the station looks for it before the change. The route takes `shooter_id` out of the body and reads the rest as the core patch. Thus an unknown field still gets 400.

`session.update` on the WebSocket keeps its fields. No client needs the shooter there.

## An archived shooter is correct

A new session refuses an archived shooter. A correction accepts one, because an old session can belong to a person who does not shoot any more. The dialog shows an archived shooter only when the session has it, so the list stays short.

## The name in the session

The snapshot has `shooter_name`, because the results board of the hub reads it. A change of the shooter sets the id and the name together. A rename of the shooter does not change old snapshots: the History reads the present name from the library with the id.

## The hub has a copy

A change on the hub changes the copy of the hub only. The collection does not download the session again while the session of the lane is the same. When the lane session changes too, the collection reports a conflict, as for each other change of a copy (FR-HUB-007).

## Only the changed fields

The dialog sends only the fields that the user changed. Two clients can then change different fields of one session at the same time.
