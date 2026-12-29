# Design

## One route for a time range

The session list has no shots, and one request for each session is slow for a screen that reads again every 5 s. The route gives only the fields that the ranking reads. The browser gives the start and the end of its local day as UTC times, so the station needs no time zone.

The core ranks the sessions in the browser (`rank_sessions_json`), as in FR-HUB-009 (A2).

## Today has two sources

The library of the hub has the ended sessions, some seconds after their end. The lanes have the active sessions. The view joins them by the session id. An ended session of a lane without a copy stays only when the view saw it active before. Else a lane that still shows its session of yesterday would be in the results of today.

## The event is the discipline and the session mode

A qualification and a final of one discipline are different competitions. The session mode (preset) separates them. The title of a session does not: the user can change it for each session.

## The best result

The ranking decides which result of a shooter is the best one, with all steps for equal totals. Two sessions without a shooter can belong to two persons, so all of them stay. The choice is off at first, because it hides results.
