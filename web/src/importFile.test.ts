/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { expect, it } from 'vitest';
import { checkSessionFile, documentText, MAX_DOCUMENT_BYTES } from './importFile';

const here = dirname(fileURLToPath(import.meta.url));

/** A file of `size` bytes that the browser cannot read. */
const unreadable = (size: number) => {
  const text = () => Promise.reject(new DOMException('gone', 'NotReadableError'));
  return { size, text, slice: () => ({ text }) } as unknown as Blob;
};

it('nfr_sec_003_the_page_has_the_document_limit_of_the_station', () => {
  const router = readFileSync(resolve(here, '../../crates/oosst-station/src/router.rs'), 'utf8');
  const limit = /API_BODY_LIMIT: usize = ([\d* ]+);/.exec(router)?.[1] ?? '';
  expect(limit.split('*').reduce((product, part) => product * Number(part), 1)).toBe(MAX_DOCUMENT_BYTES);
});

it('nfr_sec_003_a_wrong_large_file_gives_an_error_before_the_page_reads_it', async () => {
  expect(await documentText(new Blob(['{}']))).toBe('{}');
  // The error is the size, so the page did not read the file.
  await expect(documentText(unreadable(MAX_DOCUMENT_BYTES + 1))).rejects.toThrow('more than 2 MB');
  await expect(documentText(unreadable(10))).rejects.toThrow('cannot read the file');
});

it('fr_data_005_the_page_does_not_send_a_file_that_is_not_a_session_file', async () => {
  await checkSessionFile(new Blob(['SQLite format 3\0', new Uint8Array(5000)]));
  await expect(checkSessionFile(new Blob([new Uint8Array(5000)]))).rejects.toThrow(
    'not an OOSST session file',
  );
  await expect(checkSessionFile(new Blob([]))).rejects.toThrow('not an OOSST session file');
  await expect(checkSessionFile(unreadable(10))).rejects.toThrow('cannot read the file');
});
