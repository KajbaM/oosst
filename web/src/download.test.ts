import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { download, downloadFromStation, KEEP_FILE_MS } from './download';

let clicked: { href: string; name: string }[];
const release = vi.fn();

beforeEach(() => {
  clicked = [];
  release.mockClear();
  vi.useFakeTimers();
  URL.createObjectURL = vi.fn(() => 'blob:file');
  URL.revokeObjectURL = release;
  vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(function (this: HTMLAnchorElement) {
    clicked.push({ href: this.href, name: this.download });
  });
});
afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

it('fr_data_004_the_file_stays_available_after_the_click', () => {
  download('a.csv', new Blob(['1']));
  expect(clicked).toEqual([{ href: 'blob:file', name: 'a.csv' }]);
  vi.advanceTimersByTime(KEEP_FILE_MS - 1);
  expect(release).not.toHaveBeenCalled();
  vi.advanceTimersByTime(1);
  expect(release).toHaveBeenCalledWith('blob:file');
});

it('fr_data_004_a_file_of_the_station_has_the_given_name_else_the_name_of_the_station', async () => {
  const headers = { 'content-disposition': 'attachment; filename="card.json"' };
  vi.stubGlobal(
    'fetch',
    async (url: string) => new Response('{}', { headers: url === '/named' ? headers : {} }),
  );
  await downloadFromStation('/named', { fallback: 'b.json' });
  await downloadFromStation('/plain', { fallback: 'b.json' });
  await downloadFromStation('/named', { name: 'c.json' });
  expect(clicked.map((file) => file.name)).toEqual(['card.json', 'b.json', 'c.json']);
});

it('fr_data_004_a_refused_file_is_an_error_and_no_download', async () => {
  vi.stubGlobal('fetch', async () =>
    Response.json({ error: { message: 'no such preset' } }, { status: 404 }),
  );
  await expect(downloadFromStation('/gone', { fallback: 'b.json' })).rejects.toThrow();
  expect(clicked).toEqual([]);
});
