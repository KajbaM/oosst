import { useLayoutEffect, useRef, type RefObject } from 'react';

/**
 * A ref with the value of the last committed render, for callbacks and
 * effects that must not run again when the value changes. A render must not
 * write a ref: React can start a render and drop it.
 */
export function useLatest<T>(value: T): RefObject<T> {
  const ref = useRef(value);
  useLayoutEffect(() => {
    ref.current = value;
  });
  return ref;
}
