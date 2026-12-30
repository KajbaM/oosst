import { useCallback, useEffect, useRef, useState } from 'react';
import { errorProblems, requestJson } from './api';
import { t } from './i18n';
import { useLatest } from './useLatest';

interface Options<T> {
  /**
   * Reads the data of `path`. The default is one `GET` of `path`. A read of
   * several routes gives `signal` to each request. `shown` is the data at the
   * start of the read, for a value that needs the read before it.
   */
  read?: (path: string, signal: AbortSignal, shown: T | null) => Promise<T>;
  /**
   * What the data belongs to, for example the session id. The default is
   * `path`. The data of another subject goes at once. A new path of the same
   * subject keeps the shown data until its answer.
   */
  subject?: string;
  /** A new value reads the path again. The shown data stays until the answer. */
  revision?: string | number;
  /**
   * The time from an answer to the next read, also after a failed read. A
   * function gets the shown data and the error of the last read. `null`, the
   * default, stops the reads after a good answer. A failed read then starts
   * again after `RETRY_MS`.
   */
  pollMs?: number | ((data: T | null, error: string | null) => number | null);
}

export interface Loaded<T> {
  /** The last good answer for the subject; `null` before it. */
  data: T | null;
  /** The message of the last read when it failed; a good answer removes it. */
  error: string | null;
  /** No read of this subject ended yet. */
  loading: boolean;
  /** The first read of this path and revision still runs. */
  pending: boolean;
  /** Reads the path again. The promise ends with the answer, also a failed one. */
  reload: () => Promise<void>;
  /**
   * Shows newer data, for example the answer of a command. A running read
   * is older, so its answer does not count. Data of a former subject does
   * not count either. A function changes a part of the shown data; a read
   * that runs or failed then starts again, because the other parts can be new.
   */
  replace: (data: Change<T>) => void;
}

/**
 * The longest wait for an answer. A station that lost its power gives none,
 * and without a limit the next read of a poll would never start.
 */
const ANSWER_LIMIT_MS = 30_000;

/** The time from a failed read to the next try (NFR-USA-010). */
export const RETRY_MS = 3000;

type Change<T> = T | ((shown: T) => T);

interface Answer<T> {
  subject: string;
  /** The path and the revision of the read. */
  request: string;
  data: T | null;
  error: string | null;
}

interface Reader<T> {
  subject: string;
  read: () => Promise<void>;
  replace: (data: Change<T>) => void;
}

/**
 * Loads the data of a view over REST (NFR-USA-009). One read runs at a time:
 * a new path, a reload and the end of the view abort the read before it, so
 * a late answer never shows. A failed read starts again after `RETRY_MS`. A
 * `null` path reads nothing and gives no data.
 */
export function useLoad<T>(path: string | null, options: Options<T> = {}): Loaded<T> {
  const { subject = path, revision } = options;
  const request = `${path} ${revision}`;
  const [answer, setAnswer] = useState<Answer<T> | null>(null);
  const latest = useLatest(options);
  const reader = useRef<Reader<T> | null>(null);
  const last = useRef<Answer<T> | null>(null);

  useEffect(() => {
    if (path === null || subject === null) return;
    let running: AbortController | null = null;
    let timer: number | undefined;
    let limit: number | undefined;
    const stop = () => {
      window.clearTimeout(timer);
      window.clearTimeout(limit);
      running?.abort();
    };
    const shown = () => (last.current?.subject === subject ? last.current.data : null);
    const show = (data: T | null, error: string | null) => {
      running = null;
      window.clearTimeout(limit);
      last.current = { subject, request, data, error };
      setAnswer(last.current);
      const { pollMs } = latest.current;
      const delay =
        (typeof pollMs === 'function' ? pollMs(data, error) : pollMs) ?? (error === null ? null : RETRY_MS);
      if (delay != null) timer = window.setTimeout(() => void read(), delay);
    };
    const read = () => {
      stop();
      const { signal } = (running = new AbortController());
      limit = window.setTimeout(() => {
        running?.abort();
        show(shown(), t('station.noAnswer'));
      }, ANSWER_LIMIT_MS);
      const answered = (latest.current.read ?? readJson<T>)(path, signal, shown());
      return answered.then(
        (data) => {
          if (!signal.aborted) show(data, null);
        },
        (reason: unknown) => {
          if (!signal.aborted) show(shown(), errorProblems(reason));
        },
      );
    };
    reader.current = {
      subject,
      read,
      replace: (next) => {
        const old = shown();
        // After a failed read the shown data can be old, also in this part.
        const again = next instanceof Function && (running !== null || Boolean(last.current?.error));
        if (!(next instanceof Function)) {
          stop();
          show(next, null);
        } else if (old !== null) {
          stop();
          show(next(old), null);
        }
        if (again) void read();
      },
    };
    void read();
    return () => {
      stop();
      reader.current = null;
    };
  }, [path, subject, request, latest]);

  const reload = useCallback(() => reader.current?.read() ?? Promise.resolve(), []);
  const replace = useCallback(
    (data: Change<T>) => {
      if (reader.current?.subject === subject) reader.current.replace(data);
    },
    [subject],
  );
  const shown = path !== null && answer?.subject === subject ? answer : null;
  return {
    data: shown?.data ?? null,
    error: shown?.error ?? null,
    loading: path !== null && shown === null,
    pending: path !== null && answer?.request !== request,
    reload,
    replace,
  };
}

const readJson = <T>(path: string, signal: AbortSignal) => requestJson<T>(path, { signal });
