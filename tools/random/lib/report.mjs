// The report of one test: the last actions, the defects and the counts.
import { createWriteStream, mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { finished } from 'node:stream/promises';

const LAST_ACTIONS = 12;

/** A damaged file can be in a text. Its control bytes would make the log a binary file. */
const printable = (text) => text.replace(/[^\P{C}\n]+/gu, '·');

export class Report {
  /**
   * @param {string} folder the folder of the log files
   * @param {string} name the kind and the seed, at the start of each line
   */
  constructor(folder, name) {
    this.name = name;
    this.actions = [];
    this.defects = new Map();
    this.counts = new Map();
    this.notes = [];
    mkdirSync(folder, { recursive: true });
    // The writes do not wait for the disk. A busy disk would stop the test,
    // and each answer of that time would look late.
    this.actionsFile = createWriteStream(join(folder, 'actions.log'));
    this.reportFile = createWriteStream(join(folder, 'report.txt'));
  }

  /** Keeps one action of the test for the report of a defect. */
  action(text) {
    const line = `${new Date().toISOString().slice(11, 23)} ${printable(text.slice(0, 600))}`;
    this.actions.push(line);
    if (this.actions.length > LAST_ACTIONS) this.actions.shift();
    this.actionsFile.write(`${line}\n`);
  }

  /**
   * Reports a defect. Two defects with the same `key` are one defect, and
   * only the first one shows with its last actions.
   */
  defect(key, details = '') {
    const count = this.defects.get(key) ?? 0;
    this.defects.set(key, count + 1);
    if (count > 0) return;
    const text = [`[${this.name}] DEFECT: ${key}`];
    if (details) text.push(`  ${printable(details)}`);
    text.push('  last actions:', ...this.actions.map((action) => `    ${action}`));
    this.print(text.join('\n'));
  }

  count(key, number = 1) {
    this.counts.set(key, (this.counts.get(key) ?? 0) + number);
  }

  /** A line for the reader that does not change the result. */
  note(text) {
    this.print(`[${this.name}] ${text}`);
  }

  /**
   * A test that reaches nothing finds nothing. So a count below `minimum`
   * is a defect of the test.
   */
  atLeast(name, value, minimum) {
    if (value < minimum) this.defect(`the test reached too little: ${name}`, `${value}, at least ${minimum}`);
  }

  /** Prints the counts and the result. Returns the exit code. */
  finish() {
    const counts = [...this.counts].map(([key, number]) => `${key}: ${number}`).join(', ');
    this.note(counts);
    if (this.defects.size === 0) {
      this.note('no defect');
      return 0;
    }
    const list = [...this.defects].map(([key, number]) => `  ${number}x ${key}`).join('\n');
    this.print(`[${this.name}] ${this.defects.size} DEFECTS\n${list}`);
    return 1;
  }

  print(text) {
    console.log(text);
    this.reportFile.write(`${text}\n`);
  }

  /** Waits until the files have each line. */
  async close() {
    for (const file of [this.actionsFile, this.reportFile]) {
      file.end();
      await finished(file);
    }
  }
}
