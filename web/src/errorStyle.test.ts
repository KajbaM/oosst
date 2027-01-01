import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

const src = dirname(fileURLToPath(import.meta.url));

function files(folder: string, wanted: (name: string) => boolean): string[] {
  return readdirSync(folder, { withFileTypes: true }).flatMap((entry) => {
    const path = join(folder, entry.name);
    if (entry.isDirectory()) return files(path, wanted);
    return wanted(entry.name) ? [path] : [];
  });
}

/** The class names of `source` that end with "-error". */
function errorClasses(source: string): string[] {
  return [...source.matchAll(/(?<![\w-])[a-z][\w-]*-error(?![\w-])/g)].map(([name]) => name);
}

describe('NFR-USA-005 each error message looks like an error', () => {
  it('nfr_usa_005 has a style rule for each error class of a component', () => {
    const styles = files(src, (name) => name.endsWith('.css')).map((path) => readFileSync(path, 'utf8'));
    const styled = new Set(
      styles.flatMap((css) => [...css.matchAll(/\.([\w-]+-error)(?![\w-])/g)].map((m) => m[1])),
    );
    const components = files(src, (name) => name.endsWith('.tsx') && !name.includes('.test.'));
    const missing = components.flatMap((path) => {
      const names = [...readFileSync(path, 'utf8').matchAll(/className=(?:"([^"]*)"|\{([^}]*)\})/g)];
      return names
        .flatMap((match) => errorClasses(match[1] ?? match[2] ?? ''))
        .filter((name) => !styled.has(name))
        .map((name) => `${path.slice(src.length + 1)}: ${name}`);
    });
    expect(styled.size).toBeGreaterThan(5);
    expect(missing).toEqual([]);
  });
});
