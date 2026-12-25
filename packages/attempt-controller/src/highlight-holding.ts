/**
 * Where the candidate's highlights are held on the device, and the
 * operations on them, which the attempt controller loads once the attempt
 * has opened, so that the code of the first item does not wait for them:
 * the IndexedDB database {@link HIGHLIGHTS_DATABASE_NAME} where the
 * runtime has IndexedDB, and memory otherwise.
 */
import type { AttemptId } from "@provatia/kernel-client";

import {
  type HeldHighlight,
  type Highlight,
  type HighlightId,
  type HighlightRegion,
  HIGHLIGHTS_DATABASE_NAME,
  MAX_HIGHLIGHTS,
  MAX_NOTE_LENGTH,
} from "./highlights.js";
import { StoreWait } from "./store-wait.js";

/** The version of the record of a highlight. */
const RECORD_VERSION = 1;

/** What the operations act on: the highlights of one attempt. */
interface Holding {
  readonly attempt: AttemptId;
  /** The highlights the snapshot shows. */
  readonly shown: () => readonly Highlight[];
  /** Shows `highlights` in the snapshot. */
  readonly show: (highlights: readonly Highlight[]) => void;
  /** Reports `error` as the snapshot's failure. */
  readonly fail: (error: unknown) => void;
  /** Whether the attempt is completed, after which nothing is held. */
  readonly isCompleted: () => boolean;
}

/** Where highlights are held. */
interface Records {
  put(highlight: HeldHighlight): Promise<void>;
  delete(id: HighlightId): Promise<void>;
  /**
   * The records of `attempt`, of the record version, once those of every
   * other attempt are removed; with none, every record is removed.
   */
  keep(attempt: AttemptId | undefined): Promise<unknown[]>;
}

/**
 * The records of the IndexedDB database {@link HIGHLIGHTS_DATABASE_NAME},
 * whose store `highlights` an index `attempt` reaches. A request opens the
 * database where it is not open, as after the browser closed it.
 */
function indexedDbRecords(): Records {
  let database: Promise<IDBDatabase> | undefined;
  /**
   * Runs `request` in a transaction of the store, which commits at once
   * where it makes one request, so that a page being left keeps a write.
   */
  const run = async (
    request: (highlights: IDBObjectStore) => void,
    isOne = true,
  ): Promise<void> => {
    database ??= new Promise<IDBDatabase>((resolve, reject) => {
      const opening = indexedDB.open(HIGHLIGHTS_DATABASE_NAME, 1);
      opening.onupgradeneeded = () => {
        opening.result
          .createObjectStore("highlights", { keyPath: "id" })
          .createIndex("attempt", "attempt");
      };
      opening.onsuccess = () => {
        const opened = opening.result;
        opened.onclose = opened.onversionchange = () => {
          opened.close();
          database = undefined;
        };
        resolve(opened);
      };
      opening.onerror = () => {
        database = undefined;
        reject(opening.error ?? new Error("the highlights cannot be opened"));
      };
    });
    const transaction = (await database).transaction("highlights", "readwrite");
    request(transaction.objectStore("highlights"));
    if (isOne) {
      transaction.commit();
    }
    await new Promise<void>((resolve, reject) => {
      transaction.oncomplete = () => {
        resolve();
      };
      transaction.onabort = () => {
        reject(transaction.error ?? new Error("a highlight was not held"));
      };
    });
  };
  return {
    put: (highlight) =>
      run((highlights) =>
        highlights.put({ version: RECORD_VERSION, ...highlight }),
      ),
    delete: (id) => run((highlights) => highlights.delete(id)),
    async keep(attempt) {
      const kept: unknown[] = [];
      await run((highlights) => {
        const cursoring = highlights.openCursor();
        cursoring.onsuccess = () => {
          const cursor = cursoring.result;
          if (cursor !== null) {
            const record = cursor.value as Partial<HeldHighlight> & {
              version?: unknown;
            };
            if (record.attempt !== attempt || attempt === undefined) {
              cursor.delete();
            } else if (record.version === RECORD_VERSION) {
              kept.push(record);
            }
            cursor.continue();
          }
        };
      }, false);
      return kept;
    },
  };
}

/** Records in memory, for a runtime without IndexedDB. */
function memoryRecords(): Records {
  const held = new Map<HighlightId, HeldHighlight>();
  return {
    put(highlight) {
      held.set(highlight.id, highlight);
      return Promise.resolve();
    },
    delete(id) {
      held.delete(id);
      return Promise.resolve();
    },
    keep(attempt) {
      for (const [id, highlight] of held) {
        if (highlight.attempt !== attempt) {
          held.delete(id);
        }
      }
      return Promise.resolve([...held.values()]);
    },
  };
}

/** The records of the device, once asked for. */
let device: Records | undefined;

/** The records of the device. */
function records(): Records {
  device ??= "indexedDB" in globalThis ? indexedDbRecords() : memoryRecords();
  return device;
}

/**
 * Whether `value` is a highlight of `attempt` that may be held and shown:
 * one whose passage is as long as its text and whose note is no longer
 * than {@link MAX_NOTE_LENGTH}.
 */
function isHeldHighlight(
  value: unknown,
  attempt: AttemptId,
): value is HeldHighlight {
  const held = value as Partial<HeldHighlight> | null;
  return (
    held?.attempt === attempt &&
    typeof held.id === "string" &&
    (held.region?.kind === "item" || held.region?.kind === "stimulus") &&
    typeof held.region.identifier === "string" &&
    typeof held.text === "string" &&
    held.text.length > 0 &&
    Number.isSafeInteger(held.start) &&
    (held.start ?? -1) >= 0 &&
    held.end === (held.start ?? 0) + held.text.length &&
    typeof held.note === "string" &&
    held.note.length <= MAX_NOTE_LENGTH
  );
}

/**
 * Shows the highlights the device holds for the attempt that may be
 * shown, at most {@link MAX_HIGHLIGHTS}, and removes those of any other
 * attempt, since a device holds those of one attempt at a time.
 */
async function load(holding: Holding): Promise<void> {
  const held = (await records().keep(holding.attempt)).filter((highlight) =>
    isHeldHighlight(highlight, holding.attempt),
  );
  if (held.length === 0) {
    return;
  }
  // Those made while the device was read stay.
  const made = holding.shown();
  holding.show([
    ...held
      .filter(({ id }) => !made.some((shown) => shown.id === id))
      .slice(0, MAX_HIGHLIGHTS - made.length)
      .map(({ id, region, start, end, text, note }) => ({
        id,
        region,
        start,
        end,
        text,
        note,
      })),
    ...made,
  ]);
}

/** Removes every highlight and note from the device. */
export async function forget(): Promise<void> {
  await records().keep(undefined);
}

/**
 * The operations on the candidate's highlights of an attempt, which
 * `AttemptController.highlights` gives: each shows its change in the
 * snapshot at once, and holds it on the device.
 */
export class Highlighting {
  readonly #holding: Holding;
  /** Reports a device that fails, or that never answers. */
  readonly #wait: StoreWait;

  /**
   * The highlights of `holding`, once the device's are shown, which they
   * are as the operations are made.
   */
  constructor(holding: Holding) {
    this.#holding = holding;
    this.#wait = new StoreWait(holding.fail);
    void this.#wait.answer(load(holding));
  }

  /**
   * Highlights the passage of `region` from `start` to `end`, whose text
   * is `text`, and gives the highlight. Throws a `RangeError` where the
   * attempt holds {@link MAX_HIGHLIGHTS} already, which its message names,
   * and where `text` is not as long as the passage.
   */
  highlight(
    region: HighlightRegion,
    start: number,
    end: number,
    text: string,
  ): Highlight {
    const highlights = this.#holding.shown();
    if (highlights.length >= MAX_HIGHLIGHTS) {
      throw new RangeError(
        `an attempt holds at most ${String(MAX_HIGHLIGHTS)} highlights`,
      );
    }
    const made: Highlight = {
      id: crypto.randomUUID() as HighlightId,
      region: { kind: region.kind, identifier: region.identifier },
      start,
      end,
      text,
      note: "",
    };
    this.#hold([...highlights, made], made);
    return made;
  }

  /** Removes every highlight and note from the device. */
  forget(): Promise<void> {
    return forget();
  }

  /** Takes off the highlight `id`, with its note. */
  removeHighlight(id: HighlightId): void {
    const { shown, show } = this.#holding;
    const highlights = shown();
    if (highlights.some((held) => held.id === id)) {
      show(highlights.filter((held) => held.id !== id));
      void this.#wait.answer(records().delete(id));
    }
  }

  /**
   * Makes `note` the note of the highlight `id`, an empty one deleting it.
   * Throws a `RangeError` for a note longer than {@link MAX_NOTE_LENGTH}.
   */
  writeNote(id: HighlightId, note: string): void {
    const highlights = this.#holding.shown();
    const written = highlights.find((held) => held.id === id);
    if (written !== undefined && written.note !== note) {
      const noted = { ...written, note };
      this.#hold(
        highlights.map((held) => (held === written ? noted : held)),
        noted,
      );
    }
  }

  /**
   * Shows `highlights`, and holds `changed`, one of them, on the device;
   * throws a `RangeError` for one that may not be held.
   */
  #hold(highlights: readonly Highlight[], changed: Highlight): void {
    const { attempt, show, isCompleted } = this.#holding;
    const held = { ...changed, attempt };
    if (!isHeldHighlight(held, attempt)) {
      throw new RangeError("the highlight or its note is out of bounds");
    }
    if (isCompleted()) {
      return;
    }
    show(highlights);
    void this.#wait.answer(records().put(held));
  }
}
