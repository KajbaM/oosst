import { useCallback, useState, type Dispatch, type SetStateAction } from 'react';

/**
 * A state that belongs to `subject`, for example the marks of one session
 * (NFR-USA-009). Another subject starts with `initial` in the same render,
 * so the state of the former subject never shows. A late change of the
 * former subject does not count.
 */
export function useStateOf<T>(
  subject: string | number | null | undefined,
  initial: T,
): [T, Dispatch<SetStateAction<T>>] {
  const [held, setHeld] = useState({ subject, value: initial });
  if (held.subject !== subject) setHeld({ subject, value: initial });
  const set = useCallback(
    (next: SetStateAction<T>) =>
      setHeld((current) => {
        if (current.subject !== subject) return current;
        const value = next instanceof Function ? next(current.value) : next;
        return Object.is(value, current.value) ? current : { subject, value };
      }),
    [subject],
  );
  return [held.subject === subject ? held.value : initial, set];
}
