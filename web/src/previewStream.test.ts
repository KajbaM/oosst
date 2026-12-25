import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { PictureReader, pictureView, readPreview } from './previewStream';

/** The preview stream of the UI (change `preview-fetch-stream`). */

const framed = (...pictures: number[][]) =>
  Uint8Array.from(pictures.flatMap((picture) => [picture.length, 0, 0, 0, ...picture]));

/** A station answer whose stream the test writes. */
function answer() {
  let control!: ReadableStreamDefaultController<Uint8Array>;
  const body = new ReadableStream<Uint8Array>({ start: (controller) => void (control = controller) });
  return { response: new Response(body), control };
}

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe('FR-COACH-002 the pictures of the stream', () => {
  it('fr_coach_002_a_picture_can_arrive_in_parts', () => {
    const reader = new PictureReader();
    const bytes = framed([1, 2, 3], [4, 5]);
    const got: number[][] = [];
    for (const byte of bytes) {
      const picture = reader.add(Uint8Array.of(byte));
      if (picture) got.push([...picture]);
    }
    expect(got).toEqual([
      [1, 2, 3],
      [4, 5],
    ]);
  });

  it('fr_coach_002_the_newest_picture_of_one_read_counts', () => {
    const reader = new PictureReader();
    const bytes = framed([1], [2], [3, 3]);
    expect([...(reader.add(bytes.slice(0, bytes.length - 1)) ?? [])]).toEqual([2]);
    expect([...(reader.add(bytes.slice(-1)) ?? [])]).toEqual([3, 3]);
  });
});

describe('FR-COACH-002 reading the preview', () => {
  const settle = () => vi.advanceTimersByTimeAsync(0);

  beforeEach(() => void vi.useFakeTimers());

  it('nfr_usa_005_a_broken_stream_opens_again_and_then_gives_the_reason', async () => {
    const lost = 'The camera is not connected.';
    const streams = [answer(), answer()];
    const refused = new Response(JSON.stringify({ error: { code: 'unavailable', message: lost } }), {
      status: 503,
    });
    // The station refuses the stream two times while the camera is away.
    const answers = [streams[0].response, refused.clone(), refused.clone(), streams[1].response];
    const fetchMock = vi.fn(async () => answers.shift() ?? refused.clone());
    vi.stubGlobal('fetch', fetchMock);
    const onPicture = vi.fn();
    const onError = vi.fn();
    void readPreview('/preview', new AbortController().signal, onPicture, onError);
    await settle();
    streams[0].control.enqueue(framed([1]));
    await settle();
    expect(onPicture).toHaveBeenCalledTimes(1);

    // The camera is away for a short time: the preview continues.
    streams[0].control.error(new Error('broken'));
    await vi.advanceTimersByTimeAsync(1500);
    expect(fetchMock).toHaveBeenCalledTimes(4);
    streams[1].control.enqueue(framed([2]));
    await settle();
    expect(onPicture).toHaveBeenCalledTimes(2);
    expect(onError).not.toHaveBeenCalled();

    // The camera does not return: the station gives the reason.
    streams[1].control.close();
    await vi.advanceTimersByTimeAsync(4500);
    expect(onError).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(500);
    expect(onError.mock.calls).toEqual([[lost]]);
    await vi.advanceTimersByTimeAsync(10_000);
    expect(fetchMock).toHaveBeenCalledTimes(14);
  });

  it('nfr_usa_005_an_answer_that_time_does_not_change_stops_at_once', async () => {
    const stream = answer();
    const gone = new Response(JSON.stringify({ error: { code: 'forbidden', message: 'Not paired.' } }), {
      status: 403,
    });
    const answers = [stream.response, gone];
    const fetchMock = vi.fn(async () => answers.shift()!);
    vi.stubGlobal('fetch', fetchMock);
    const onError = vi.fn();
    void readPreview('/preview', new AbortController().signal, vi.fn(), onError);
    await settle();
    stream.control.enqueue(framed([1]));
    await settle();
    stream.control.close();
    await vi.advanceTimersByTimeAsync(500);
    expect(onError.mock.calls).toEqual([['Not paired.']]);
    expect(fetchMock).toHaveBeenCalledTimes(2);
  });

  it('nfr_usa_005_a_stream_without_a_picture_does_not_open_again', async () => {
    const stream = answer();
    const fetchMock = vi.fn(async () => stream.response);
    vi.stubGlobal('fetch', fetchMock);
    const onError = vi.fn();
    void readPreview('/preview', new AbortController().signal, vi.fn(), onError);
    await settle();
    stream.control.close();
    await vi.advanceTimersByTimeAsync(5000);
    expect(onError.mock.calls).toEqual([['']]);
    expect(fetchMock).toHaveBeenCalledTimes(1);
  });

  it('nfr_rel_018_the_preview_continues_when_the_network_returns_after_a_sleep', async () => {
    const streams = [answer(), answer()];
    let network = true;
    const fetchMock = vi.fn(async () => {
      if (!network) throw new TypeError('Failed to fetch');
      return streams.shift()!.response;
    });
    vi.stubGlobal('fetch', fetchMock);
    const [before, after] = streams;
    const onPicture = vi.fn();
    const onError = vi.fn();
    void readPreview('/preview', new AbortController().signal, onPicture, onError);
    await settle();
    before.control.enqueue(framed([1]));
    await settle();
    network = false;
    before.control.error(new Error('broken'));
    await vi.advanceTimersByTimeAsync(10_000);
    expect(onError).not.toHaveBeenCalled();
    network = true;
    await vi.advanceTimersByTimeAsync(500);
    after.control.enqueue(framed([2]));
    await settle();
    expect(onPicture).toHaveBeenCalledTimes(2);

    // The station does not return: the preview says that it stopped.
    network = false;
    after.control.error(new Error('broken'));
    await vi.advanceTimersByTimeAsync(40_000);
    expect(onError.mock.calls).toEqual([['']]);
  });

  it('nfr_usa_005_a_station_without_an_answer_stops_the_first_request', async () => {
    const fetchMock = vi.fn(async () => Promise.reject(new TypeError('Failed to fetch')));
    vi.stubGlobal('fetch', fetchMock);
    const onError = vi.fn();
    void readPreview('/preview', new AbortController().signal, vi.fn(), onError);
    await settle();
    expect(onError.mock.calls).toEqual([['']]);
    expect(fetchMock).toHaveBeenCalledTimes(1);
  });

  it('fr_coach_002_a_closed_preview_ends_its_request_and_reports_nothing', async () => {
    const stream = answer();
    const fetchMock = vi.fn(async (_: string, init: RequestInit) => {
      init.signal?.addEventListener('abort', () => stream.control.error(new Error('aborted')));
      return stream.response;
    });
    vi.stubGlobal('fetch', fetchMock);
    const stop = new AbortController();
    const onError = vi.fn();
    void readPreview('/preview', stop.signal, vi.fn(), onError);
    await settle();
    stream.control.enqueue(framed([1]));
    await settle();
    stop.abort();
    await vi.advanceTimersByTimeAsync(5000);
    expect(onError).not.toHaveBeenCalled();
    expect(fetchMock).toHaveBeenCalledTimes(1);
  });
});

describe('FR-COACH-002 the shown picture', () => {
  it('fr_coach_002_a_slow_browser_shows_the_newest_picture_and_frees_the_old_ones', () => {
    const used = new Set<string>();
    let count = 0;
    vi.stubGlobal('URL', {
      createObjectURL: (picture: Blob) => {
        const url = `blob:${(count += 1)}-${picture.size}`;
        used.add(url);
        return url;
      },
      revokeObjectURL: (url: string) => used.delete(url),
    });
    const image = document.createElement('img');
    const loaded = () => image.dispatchEvent(new Event('load'));
    const view = pictureView(image);
    const picture = (size: number) => new Blob(['x'.repeat(size)]);
    view.show(picture(1));
    view.show(picture(2));
    view.show(picture(3));
    expect(image.src).toBe('blob:1-1');
    loaded();
    expect(image.src).toBe('blob:2-3');
    // The picture in view keeps its data until the next one is there.
    expect([...used]).toEqual(['blob:1-1', 'blob:2-3']);
    loaded();
    expect([...used]).toEqual(['blob:2-3']);

    view.show(picture(4));
    image.dispatchEvent(new Event('error'));
    view.show(picture(5));
    expect(image.src).toBe('blob:4-5');
    view.end();
    expect(used.size).toBe(0);
    expect(image.hasAttribute('src')).toBe(false);
  });
});
