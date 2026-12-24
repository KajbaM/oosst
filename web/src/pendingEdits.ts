/** One settings patch that waits for its answer. */
export interface PendingPatch {
  id: number;
  /** The number of edits of each sent field when the patch was sent. */
  edits: Readonly<Record<string, number>>;
}

/**
 * Keeps the edits that the user makes while a settings patch waits for its
 * answer (FR-SET-001). Without it, the answer to the first change puts the
 * former value back over the text that the user types now.
 */
export class PendingEdits {
  private readonly edits: Record<string, number> = {};
  private readonly waiting: Record<string, { id: number; text: string | null; edits: number }> = {};
  private lastId = 0;
  private answeredId = 0;

  /** Call it for each edit of the input text of `path`. */
  edited(path: string): void {
    this.edits[path] = this.count(path) + 1;
  }

  /**
   * True when a committed text must go to the station. `differs` says if the
   * text differs from the stored value. While a patch of the field waits,
   * the stored value is not current, so the text of that patch counts. A
   * field without a later edit has nothing to send.
   */
  mustSend(path: string, text: string, differs: boolean): boolean {
    const waiting = this.waiting[path];
    return waiting ? waiting.edits !== this.count(path) && waiting.text !== text : differs;
  }

  /** Registers a patch. A text of `null` stands for the schema default. */
  sent(texts: Readonly<Record<string, string | null>>): PendingPatch {
    this.lastId += 1;
    const id = this.lastId;
    const edits: Record<string, number> = {};
    for (const [path, text] of Object.entries(texts)) {
      edits[path] = this.count(path);
      this.waiting[path] = { id, text, edits: this.count(path) };
    }
    return { id, edits };
  }

  /**
   * Ends the wait for a patch. `paths` are the fields whose input shows the
   * answer: no later patch and no later edit changes them. `newest` is false
   * when the answer to a later patch arrived first; the settings document of
   * this answer is then old.
   */
  answered(patch: PendingPatch): { paths: string[]; newest: boolean } {
    const paths: string[] = [];
    for (const [path, edits] of Object.entries(patch.edits)) {
      if (this.waiting[path]?.id !== patch.id) continue;
      delete this.waiting[path];
      if (this.count(path) === edits) paths.push(path);
    }
    const newest = patch.id > this.answeredId;
    if (newest) this.answeredId = patch.id;
    return { paths, newest };
  }

  private count(path: string): number {
    return this.edits[path] ?? 0;
  }
}
