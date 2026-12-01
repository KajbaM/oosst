import type { ChildProcess } from 'node:child_process';
import { rmSync } from 'node:fs';

/**
 * Stops a station process that a test started, and waits until it ends.
 * After 5 s it kills the process.
 */
export async function stopProcess(child: ChildProcess): Promise<void> {
  if (child.exitCode !== null || child.signalCode !== null) return;
  const ended = new Promise<void>((resolve) => child.once('exit', () => resolve()));
  child.kill();
  const timer = setTimeout(() => child.kill('SIGKILL'), 5_000);
  await ended;
  clearTimeout(timer);
}

/**
 * Removes the folder of a test station. Windows keeps a file open for a
 * short time after its process ends, so a busy file is tried again
 * (`EBUSY` on the library file in CI).
 */
export function removeFolder(folder: string): void {
  rmSync(folder, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
}

/** Stops the station of a test file, then removes its folder. */
export async function stopStation(station: ChildProcess | null, folder: string): Promise<void> {
  if (station) await stopProcess(station);
  removeFolder(folder);
}
