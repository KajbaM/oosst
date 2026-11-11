/// <reference types="node" />
import { readdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

// Windows and macOS file systems ignore the case of file names. Two modules
// whose names differ only in case resolve to the same file there, and the
// TypeScript build fails (TS1149, TS1261). Linux does not show the problem.
const here = dirname(fileURLToPath(import.meta.url));

function moduleNames(directory: string): string[] {
  return readdirSync(directory).filter((name) => /\.(ts|tsx)$/.test(name) && !/\.test\.tsx?$/.test(name));
}

function caseCollisions(names: string[]): string[][] {
  const groups = new Map<string, string[]>();
  for (const name of names) {
    const key = name.replace(/\.tsx?$/, '').toLowerCase();
    groups.set(key, [...(groups.get(key) ?? []), name]);
  }
  return [...groups.values()].filter((group) => group.length > 1);
}

describe('module file names', () => {
  it('finds a collision that differs only in case', () => {
    expect(caseCollisions(['audioDetection.ts', 'AudioDetection.tsx', 'App.tsx'])).toEqual([
      ['audioDetection.ts', 'AudioDetection.tsx'],
    ]);
  });

  for (const directory of [here, join(here, '..', 'e2e')]) {
    it(`has no names that differ only in case in ${directory.split(/[\\/]/).slice(-1)[0]}`, () => {
      expect(caseCollisions(moduleNames(directory))).toEqual([]);
    });
  }
});
