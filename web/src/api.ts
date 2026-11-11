export async function requestJson<T>(path: string, init?: RequestInit): Promise<T> {
  const response = await fetch(path, {
    ...init,
    headers: { 'content-type': 'application/json', ...init?.headers },
  });
  if (!response.ok) {
    const body = await response.text();
    throw new Error(body || `Request failed (${response.status})`);
  }
  return response.json() as Promise<T>;
}

/** The message of a docs/17 §4 error body, or the plain error text. */
export function errorMessage(reason: unknown): string {
  const text = reason instanceof Error ? reason.message : String(reason);
  try {
    const body: unknown = JSON.parse(text);
    if (typeof body === 'object' && body !== null && 'error' in body) {
      const error = (body as { error: { message?: unknown } }).error;
      if (typeof error.message === 'string') return error.message;
    }
  } catch {
    // The body is not JSON: show it as it is.
  }
  return text;
}
