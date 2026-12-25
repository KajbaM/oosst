import { errorMessage, stationFetch } from './api';

/** The wait before the preview opens a stream again that broke. */
const REOPEN_MS = 500;
/** The requests without an answer after a break, about 30 s. */
const RETRIES = 60;
/** How long after a break the station may refuse the stream. A camera that
 * was away for a moment is ready again after 1 to 2 s. */
const REFUSED_MS = 5000;

/**
 * Takes the pictures out of the bytes of a preview stream with
 * `framing=length`: the length of each picture (`u32`, little endian), then
 * the picture (docs/17 §3.5.3).
 */
export class PictureReader {
  private bytes = new Uint8Array(0);

  /** Adds the bytes that arrived. Returns the newest complete picture, or `null`. */
  add(arrived: Uint8Array): Uint8Array<ArrayBuffer> | null {
    const bytes = new Uint8Array(this.bytes.length + arrived.length);
    bytes.set(this.bytes);
    bytes.set(arrived, this.bytes.length);
    const view = new DataView(bytes.buffer);
    let start = 0;
    let newest: Uint8Array<ArrayBuffer> | null = null;
    while (bytes.length >= start + 4) {
      const end = start + 4 + view.getUint32(start, true);
      if (end > bytes.length) break;
      newest = bytes.slice(start + 4, end);
      start = end;
    }
    this.bytes = bytes.slice(start);
    return newest;
  }
}

/** Reads one stream until it ends. Returns the number of reads with a picture. */
async function readPictures(
  body: ReadableStream<Uint8Array>,
  onPicture: (picture: Blob) => void,
): Promise<number> {
  const reader = body.getReader();
  const pictures = new PictureReader();
  let count = 0;
  try {
    for (;;) {
      const { done, value } = await reader.read();
      if (done) return count;
      const picture = pictures.add(value);
      if (!picture) continue;
      count += 1;
      onPicture(new Blob([picture], { type: 'image/jpeg' }));
    }
  } catch {
    // The stream broke, for example at a loss of the camera.
    return count;
  }
}

/**
 * Reads the preview stream of `source` until `signal` stops it. A stream
 * that breaks after a picture opens again, so the preview continues when
 * the camera returns, or the network after a sleep of the device. Without a
 * new picture, `onError` gets the reason of the station, or an empty text
 * when the station gave none (NFR-USA-005).
 */
export async function readPreview(
  source: string,
  signal: AbortSignal,
  onPicture: (picture: Blob) => void,
  onError: (reason: string) => void,
): Promise<void> {
  let reason = '';
  // The requests that may still fail: none before the first picture.
  let retries = 0;
  // The time of the last break after a picture.
  let brokenAt = Number.NEGATIVE_INFINITY;
  for (;;) {
    const response = await stationFetch(source, { signal, cache: 'no-store' }).catch(() => null);
    if (signal.aborted) return;
    if (response && !(response.ok && response.body)) {
      reason = errorMessage(await response.text().catch(() => ''));
      if (response.status !== 503 || performance.now() - brokenAt >= REFUSED_MS) break;
    } else if (response?.body) {
      if ((await readPictures(response.body, onPicture)) === 0) break;
      reason = '';
      retries = RETRIES;
      brokenAt = performance.now();
    } else if (retries === 0) break;
    else retries -= 1;
    await new Promise((done) => setTimeout(done, REOPEN_MS));
    if (signal.aborted) return;
  }
  if (!signal.aborted) onError(reason);
}

/**
 * Shows the pictures in `image`, one after the other. A picture that comes
 * while the browser decodes the last one replaces the picture that waits,
 * so a slow device shows the newest picture and does not fall behind.
 * Returns the function that ends this.
 */
export function pictureView(image: HTMLImageElement): { show: (picture: Blob) => void; end: () => void } {
  let shown: string | null = null;
  let loading: string | null = null;
  let waiting: Blob | null = null;
  const release = (url: string | null) => url !== null && URL.revokeObjectURL(url);
  const load = (picture: Blob) => {
    loading = URL.createObjectURL(picture);
    image.src = loading;
  };
  const settled = () => {
    release(shown);
    shown = loading;
    loading = null;
    const next = waiting;
    waiting = null;
    if (next) load(next);
  };
  image.addEventListener('load', settled);
  // A damaged picture: the next one follows.
  image.addEventListener('error', settled);
  return {
    show: (picture) => {
      if (loading === null) load(picture);
      else waiting = picture;
    },
    end: () => {
      image.removeEventListener('load', settled);
      image.removeEventListener('error', settled);
      image.removeAttribute('src');
      release(shown);
      release(loading);
    },
  };
}
