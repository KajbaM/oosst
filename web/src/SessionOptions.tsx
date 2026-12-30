import { memo } from 'react';
import { sessionOption, type SessionChoice } from './sessionOption';

/**
 * The saved sessions as the options of a select. A library can have
 * hundreds of sessions, so the options draw again only with a new list.
 */
const SessionOptions = memo(function SessionOptions({ sessions }: { sessions: readonly SessionChoice[] }) {
  return sessions.map((session) => (
    <option key={session.id} value={session.id}>
      {sessionOption(session)}
    </option>
  ));
});

export default SessionOptions;
