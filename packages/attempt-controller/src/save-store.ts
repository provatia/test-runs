import type {
  AttemptId,
  ItemKey,
  QtiValue,
  ResponseId,
  SaveId,
} from "@provatia/kernel-client";

import { commitAtOnce, deviceRecords } from "./device-records.js";
import { NoDeviceStoreError } from "./errors.js";

/**
 * The name of the IndexedDB database {@link indexedDbStore} holds saves in
 * unless it is given another.
 */
const DEFAULT_DATABASE_NAME = "provatia-saves";

/**
 * The version of the record {@link indexedDbStore} writes for each save.
 * The store leaves those of a later version, which `list` counts as
 * unreadable, to the store that wrote them. A version that changes the
 * record's form converts the records of the version before it in the
 * database's upgrade, which a connection open in another page lets proceed by
 * closing on `versionchange`.
 */
const RECORD_VERSION = 1;

/**
 * A response held on the device until the kernel acknowledges or refuses
 * it, sent as often as that takes under one save identifier.
 */
export interface HeldSave {
  readonly id: SaveId;
  readonly attempt: AttemptId;
  readonly item: ItemKey;
  readonly response: ResponseId;
  /** The response, unless a portable custom interaction gave its state alone. */
  readonly value: QtiValue | undefined;
  /** The state a portable custom interaction reported with the response. */
  readonly state?: string | undefined;
  /**
   * What the kernel had recorded in its place as it was given, or once the
   * kernel took the one given before it, as far as the page knew.
   */
  readonly replaces: QtiValue | undefined;
  /**
   * Its place in the order in which the candidate gave the responses, in
   * every page of the device.
   */
  readonly order: number;
}

/** A save as {@link indexedDbStore} writes it. */
type SaveRecord = HeldSave & { version: number };

/**
 * The saves a store holds for an attempt.
 */
export interface HeldSaves {
  /** The saves the store can read, in any order. */
  readonly saves: readonly HeldSave[];
  /**
   * How many records held for the attempt the store cannot read, as those of
   * a later version. They stay held until the attempt's saves are cleared, and
   * are not sent.
   */
  readonly unreadable: number;
}

/**
 * Where saves are held on the device. A host that holds them elsewhere
 * implements it and names it in the options of `AttemptController.open`.
 *
 * @example
 * ```ts
 * import {
 *   AttemptController,
 *   type AttemptId,
 *   memoryStore,
 *   type SaveStore,
 * } from "@provatia/attempt-controller";
 *
 * // Holds saves in memory, and tells the host's monitoring how many the
 * // kernel has not acknowledged.
 * declare function reportHeld(count: number): void;
 *
 * const memory = memoryStore();
 * const report = async (attempt: AttemptId) => {
 *   reportHeld((await memory.list(attempt)).saves.length);
 * };
 * const countingStore: SaveStore = {
 *   async put(save) {
 *     await memory.put(save);
 *     await report(save.attempt);
 *   },
 *   list: (attempt) => memory.list(attempt),
 *   async update(attempt, change) {
 *     await memory.update(attempt, change);
 *     await report(attempt);
 *   },
 *   async clear(attempt) {
 *     await memory.clear(attempt);
 *     await report(attempt);
 *   },
 * };
 * await AttemptController.open(
 *   { baseUrl: "https://kernel.example", candidateSessionToken: "ten_06hzp1s2bq4m9c7xk3d5r8tvwa_<64 hexadecimal digits>" },
 *   { store: countingStore },
 * );
 * ```
 */
export interface SaveStore {
  /** Writes `save`, replacing a held save with its identifier. */
  put(save: HeldSave): Promise<void>;
  /** The saves held for `attempt`, whichever page wrote them. */
  list(attempt: AttemptId): Promise<HeldSaves>;
  /**
   * Has each save that `list` gives for `attempt` give way to what `change`
   * makes of it, or to nothing where that is `undefined`: all of them at once,
   * or none. A store that holds a save in two places calls `change` for each,
   * so it does nothing but answer.
   */
  update(
    attempt: AttemptId,
    change: (save: HeldSave) => HeldSave | undefined,
  ): Promise<void>;
  /**
   * Removes every record held for `attempt`, those it cannot read among
   * them, once the attempt is completed and the kernel takes no save of it.
   */
  clear(attempt: AttemptId): Promise<void>;
}

/** The local storage of a page: a worker, which has IndexedDB, has none. */
declare const localStorage: {
  setItem: (key: string, text: string) => void;
  removeItem: (key: string) => void;
};

/**
 * The records that the pages of the device hold in the local storage beside the
 * IndexedDB database `name`, by their keys: those the database has not taken.
 * A page that is being left writes there to the end, and not always to
 * IndexedDB: WebKit drops a transaction begun as the candidate goes back. One
 * that another page is still writing is taken up from there as it would be from
 * the database: the kernel records a save once, by its identifier.
 */
function recordsBeside(name: string): (readonly [string, SaveRecord])[] {
  try {
    return Object.entries<unknown>(localStorage)
      .filter(([key]) => key.startsWith(`${name}/`))
      .map(([key, text]) => [key, JSON.parse(text as string) as SaveRecord]);
  } catch {
    // There is none, or the browser refuses it.
    return [];
  }
}

/**
 * Holds `record` beside the database `name`, as {@link recordsBeside} reads it,
 * until what it gives is called.
 */
function holdBeside(name: string, record: SaveRecord): () => void {
  try {
    const key = `${name}/${record.id}`;
    localStorage.setItem(key, JSON.stringify(record));
    return () => localStorage.removeItem(key);
  } catch {
    // Refused, missing, or full, as for a large file: the database holds it.
    return () => undefined;
  }
}

/**
 * Removes from the device every response held in the IndexedDB database
 * `name`, or beside it, of every attempt, as a host does once it learns that
 * the attempt continues in another browser, from which they can no longer be
 * sent (`specs/player/attempt-controller` "Responses leave a browser the
 * attempt has left"). Resolves once the database is deleted: a store that holds
 * it open closes it.
 */
export async function forgetHeldResponses(
  name = DEFAULT_DATABASE_NAME,
): Promise<void> {
  if (!("indexedDB" in globalThis)) {
    return;
  }
  for (const [key] of recordsBeside(name)) {
    localStorage.removeItem(key);
  }
  await new Promise<void>((resolve, reject) => {
    const deleting = indexedDB.deleteDatabase(name);
    deleting.onsuccess = () => resolve();
    deleting.onerror = () => {
      reject(deleting.error ?? new Error(`${name} cannot be deleted`));
    };
  });
}

/**
 * Holds saves in IndexedDB, where they survive the page being closed, and each
 * in the local storage as well until its transaction has ended. A save is a
 * record whose form has a version; `list` counts one of a later version as
 * unreadable, leaving it held.
 */
export function indexedDbStore(name = DEFAULT_DATABASE_NAME): SaveStore {
  const run = deviceRecords(name, "saves");
  const read = (saves: IDBObjectStore, attempt: AttemptId) =>
    saves.index("attempt").getAll(attempt) as IDBRequest<SaveRecord[]>;
  const update = async (
    attempt: AttemptId,
    change: (record: SaveRecord) => HeldSave | undefined,
  ) => {
    for (const [key, record] of recordsBeside(name)) {
      const changed = record.attempt === attempt ? change(record) : record;
      if (changed === undefined) {
        localStorage.removeItem(key);
      } else if (changed !== record) {
        holdBeside(name, { ...changed, version: record.version });
      }
    }
    await run("readwrite", (saves) => {
      const reading = read(saves, attempt);
      reading.onsuccess = () => {
        for (const record of reading.result) {
          const changed = change(record);
          if (changed === undefined) {
            saves.delete(record.id);
          } else if (changed !== record) {
            saves.put({ ...changed, version: record.version });
          }
        }
      };
      return reading;
    });
  };
  return {
    async put(save) {
      const record = { version: RECORD_VERSION, ...save };
      const release = holdBeside(name, record);
      try {
        await run("readwrite", (saves) => commitAtOnce(saves.put(record)));
      } finally {
        release();
      }
    },
    async list(attempt) {
      // Read first, since a record leaves there once the database has it.
      const records = new Map(
        recordsBeside(name)
          .filter(([, record]) => record.attempt === attempt)
          .map(([, record]) => [record.id, record]),
      );
      for (const record of await run("readonly", (saves) =>
        read(saves, attempt),
      )) {
        records.set(record.id, record);
      }
      const saves = [...records.values()].flatMap(({ version, ...save }) =>
        version === RECORD_VERSION ? [save] : [],
      );
      return { saves, unreadable: records.size - saves.length };
    },
    update: (attempt, change) =>
      update(attempt, (record) =>
        record.version === RECORD_VERSION ? change(record) : record,
      ),
    clear: (attempt) => update(attempt, () => undefined),
  };
}

/**
 * The store of the device, {@link indexedDbStore}, for a runtime that has
 * IndexedDB.
 */
export function deviceStore(): SaveStore {
  if (!("indexedDB" in globalThis)) {
    throw new NoDeviceStoreError();
  }
  return indexedDbStore();
}

/**
 * Holds saves in memory, for a runtime without storage on the device: they
 * last as long as the process.
 */
export function memoryStore(): SaveStore {
  const held = new Map<SaveId, HeldSave>();
  const store: SaveStore = {
    put(save) {
      held.set(save.id, save);
      return Promise.resolve();
    },
    list(attempt) {
      return Promise.resolve({
        saves: [...held.values()].filter((save) => save.attempt === attempt),
        unreadable: 0,
      });
    },
    update(attempt, change) {
      for (const save of held.values()) {
        const changed = save.attempt === attempt ? change(save) : save;
        if (changed === undefined) {
          held.delete(save.id);
        } else {
          held.set(save.id, changed);
        }
      }
      return Promise.resolve();
    },
    clear: (attempt) => store.update(attempt, () => undefined),
  };
  return store;
}
