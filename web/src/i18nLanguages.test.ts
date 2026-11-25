/// <reference types="node" />
import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterEach, describe, expect, it } from 'vitest';
import { currentLanguage, hasMessage, parseCatalogue, setLanguage, t, type MessageKey } from './i18n';

const here = dirname(fileURLToPath(import.meta.url));
const args = (text: string) => [...text.matchAll(/\{(\w+)\}/g)].map((match) => match[1]).sort();

describe('NFR-I18N-003 language catalogues', () => {
  afterEach(() => setLanguage('en'));

  it('nfr_i18n_003 a catalogue file adds a language with an English fallback', () => {
    const catalogue = parseCatalogue({
      code: 'xx',
      name: 'Test language',
      messages: { 'report.page': 'Stran', 'readiness.disk.free': '{free} prosto', 'no.such.key': 'x' },
    });
    expect(catalogue).toEqual({
      code: 'xx',
      name: 'Test language',
      messages: { 'report.page': 'Stran', 'readiness.disk.free': '{free} prosto' },
    });
    setLanguage('xx', [catalogue!]);
    expect(currentLanguage()).toBe('xx');
    expect(document.documentElement.lang).toBe('xx');
    expect(t('report.page')).toBe('Stran');
    expect(t('readiness.disk.free', { free: '2 GB' })).toBe('2 GB prosto');
    // A key without a message in the catalogue falls back to English.
    expect(t('report.cancel')).toBe('Cancel');
    setLanguage('yy', [catalogue!]);
    expect(currentLanguage()).toBe('en');
    expect(t('report.page')).toBe('Page');
  });

  it('nfr_i18n_003 refuses a file of another shape', () => {
    expect(parseCatalogue(null)).toBeNull();
    expect(parseCatalogue({ code: 'en', name: 'English', messages: {} })).toBeNull();
    expect(parseCatalogue({ code: 'Slovene', name: 'x', messages: {} })).toBeNull();
    expect(parseCatalogue({ code: 'sl', name: ' ', messages: {} })).toBeNull();
    expect(parseCatalogue({ code: 'sl', name: 'Slovenščina' })).toBeNull();
    expect(parseCatalogue({ code: 'pt-BR', name: 'Português', messages: {} })?.code).toBe('pt-BR');
  });

  it('nfr_i18n_003 each catalogue file in locales has known keys and the English arguments', () => {
    const folder = join(here, 'locales');
    for (const file of readdirSync(folder).filter((name) => name.endsWith('.json'))) {
      const value: unknown = JSON.parse(readFileSync(join(folder, file), 'utf8'));
      const catalogue = parseCatalogue(value);
      expect(catalogue, file).not.toBeNull();
      expect(file).toBe(`${catalogue!.code}.json`);
      const messages = (value as { messages: Record<string, unknown> }).messages;
      for (const [key, text] of Object.entries(messages)) {
        expect(hasMessage(key), `${file}: ${key}`).toBe(true);
        expect(args(String(text)), `${file}: ${key}`).toEqual(args(t(key as MessageKey)));
      }
    }
  });
});
