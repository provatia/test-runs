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
 *   async delete(attempt, isOver) {
 *     await memory.delete(attempt, isOver);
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
   * Removes those of the saves that `list` gives for `attempt` of which
   * `isOver` is true: all of them at once, or none.
   */
  delete(
    attempt: AttemptId,
    isOver: (save: HeldSave) => boolean,
  ): Promise<void>;
  /**
   * Removes every record held for `attempt`, those it cannot read among
   * them, once the attempt is completed and the kernel takes no save of it.
   */
  clear(attempt: AttemptId): Promise<void>;
}

/**
 * Removes from the device every response held in the IndexedDB database
 * `name`, of every attempt, as a host does once it learns that the attempt
 * continues in another browser, from which they can no longer be sent
 * (`specs/player/attempt-controller` "Responses leave a browser the attempt
 * has left"). Resolves once the database is deleted: a store that
 * holds it open closes it.
 */
export async function forgetHeldResponses(
  name = DEFAULT_DATABASE_NAME,
): Promise<void> {
  if (!("indexedDB" in globalThis)) {
    return;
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
 * Holds saves in IndexedDB, where they survive the page being closed. Each save
 * is a record whose form has a version; `list` counts one of a later version as
 * unreadable, leaving it held.
 */
export function indexedDbStore(name = DEFAULT_DATABASE_NAME): SaveStore {
  const run = deviceRecords(name, "saves");
  const read = (saves: IDBObjectStore, attempt: AttemptId) =>
    saves.index("attempt").getAll(attempt) as IDBRequest<SaveRecord[]>;
  const remove = async (
    attempt: AttemptId,
    isOver: (record: SaveRecord) => boolean,
  ) => {
    await run("readwrite", (saves) => {
      const reading = read(saves, attempt);
      reading.onsuccess = () => {
        for (const { id } of reading.result.filter(isOver)) {
          saves.delete(id);
        }
      };
      return reading;
    });
  };
  return {
    async put(save) {
      await run("readwrite", (saves) =>
        commitAtOnce(saves.put({ version: RECORD_VERSION, ...save })),
      );
    },
    async list(attempt) {
      const records = await run("readonly", (saves) => read(saves, attempt));
      const saves = records.flatMap(({ version, ...save }) =>
        version === RECORD_VERSION ? [save] : [],
      );
      return { saves, unreadable: records.length - saves.length };
    },
    delete: (attempt, isOver) =>
      remove(
        attempt,
        (record) => record.version === RECORD_VERSION && isOver(record),
      ),
    clear: (attempt) => remove(attempt, () => true),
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
    delete(attempt, isOver) {
      for (const save of held.values()) {
        if (save.attempt === attempt && isOver(save)) {
          held.delete(save.id);
        }
      }
      return Promise.resolve();
    },
    clear: (attempt) => store.delete(attempt, () => true),
  };
  return store;
}
