import type {
  AttemptId,
  ItemKey,
  QtiValue,
  ResponseId,
  SaveId,
} from "@provatia/kernel-client";

import { NoDeviceStoreError } from "./errors.js";
import { isQtiValue } from "./qti-value.js";

/**
 * The name of the IndexedDB database {@link indexedDbStore} holds saves in
 * unless it is given another.
 */
export const DEFAULT_DATABASE_NAME = "provatia-saves";

/**
 * The version of the record {@link indexedDbStore} writes for each save.
 * The store deletes the records of an earlier version when it opens the
 * database, so that no response stays on the device that it cannot send,
 * and leaves those of a later version, which `list` counts as unreadable,
 * to the store that wrote them. A version that changes the record's form
 * converts the records of the version before it in the database's
 * upgrade, which a connection open in another page lets proceed by
 * closing on `versionchange`.
 */
const RECORD_VERSION = 1;

/**
 * Maximum number of records of one attempt that {@link indexedDbStore}
 * reads, the first in the order the responses were given; those after them
 * stay held, unread, and count as unreadable. An
 * attempt's saves are deleted as the kernel acknowledges them, so only a
 * device offline for many thousands of responses comes near it.
 */
const MAX_RECORDS_READ = 10_000;

/**
 * A response held on the device until the kernel acknowledges or refuses
 * it, sent as often as that takes under one save identifier.
 */
export interface HeldSave {
  readonly id: SaveId;
  readonly attempt: AttemptId;
  readonly item: ItemKey;
  readonly response: ResponseId;
  readonly value: QtiValue;
  /** The state a portable custom interaction reported with the response. */
  readonly state?: string | undefined;
  /**
   * Its place in the order in which the candidate gave the responses, in
   * every page of the device.
   */
  readonly order: number;
}

/**
 * The saves a store holds for an attempt.
 */
export interface HeldSaves {
  /** The saves the store can read, in the order they were given. */
  readonly saves: readonly HeldSave[];
  /**
   * How many records held for the attempt the store cannot read, as when
   * one is damaged. They stay held until the attempt's saves are cleared,
   * and are not sent.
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
 *   memoryStore,
 *   type SaveStore,
 * } from "@provatia/attempt-controller";
 *
 * // Holds saves in memory, and tells the host's monitoring how many the
 * // kernel has not acknowledged.
 * declare function reportHeld(count: number): void;
 *
 * const memory = memoryStore();
 * let held = 0;
 * const countingStore: SaveStore = {
 *   async put(save) {
 *     await memory.put(save);
 *     reportHeld(++held);
 *   },
 *   async delete(id) {
 *     await memory.delete(id);
 *     reportHeld(--held);
 *   },
 *   list: (attempt) => memory.list(attempt),
 *   async clear(attempt) {
 *     await memory.clear(attempt);
 *     held = 0;
 *     reportHeld(held);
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
  /** Removes the save with the identifier `id`. */
  delete(id: SaveId): Promise<void>;
  /** The saves held for `attempt`. */
  list(attempt: AttemptId): Promise<HeldSaves>;
  /**
   * Removes every record held for `attempt`, those it cannot read among
   * them, once the attempt is completed and the kernel takes no save of it.
   */
  clear(attempt: AttemptId): Promise<void>;
}

/** Whether `value` is an object other than an array. */
function isObject(value: unknown): value is Readonly<Record<string, unknown>> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/**
 * The save that `value` records, if it is a record of
 * {@link RECORD_VERSION} for `attempt`.
 */
function fromRecord(value: unknown, attempt: AttemptId): HeldSave | undefined {
  if (!isObject(value)) {
    return undefined;
  }
  const { version, ...save } = value;
  const { id, item, response, state, order } = save;
  return version === RECORD_VERSION &&
    typeof id === "string" &&
    save["attempt"] === attempt &&
    typeof item === "string" &&
    typeof response === "string" &&
    isQtiValue(save["value"]) &&
    (state === undefined || typeof state === "string") &&
    typeof order === "number"
    ? (save as unknown as HeldSave)
    : undefined;
}

/**
 * Waits for `transaction` to commit: a write is durable once its
 * transaction completes.
 */
function committed(transaction: IDBTransaction): Promise<void> {
  return new Promise<void>((resolve, reject) => {
    transaction.oncomplete = () => {
      resolve();
    };
    transaction.onerror = () => {
      reject(transaction.error ?? new Error("an IndexedDB request failed"));
    };
    // A transaction whose requests succeeded can still fail to commit, such
    // as when the device's quota is exceeded; it is then aborted without an
    // error event.
    transaction.onabort = () => {
      reject(
        transaction.error ?? new Error("an IndexedDB transaction was aborted"),
      );
    };
  });
}

/**
 * Deletes each record that the cursor `cursoring` reaches and whose value
 * `isDeleted` holds of.
 */
function deleteEach(
  cursoring: IDBRequest<IDBCursorWithValue | null>,
  isDeleted: (value: unknown) => boolean,
): void {
  cursoring.onsuccess = () => {
    const cursor = cursoring.result;
    if (cursor !== null) {
      if (isDeleted(cursor.value)) {
        cursor.delete();
      }
      cursor.continue();
    }
  };
}

/**
 * Whether `value` is a record to delete: one that is not an object or
 * whose version is not a number from {@link RECORD_VERSION}, which no
 * version of the store can read.
 */
function isOutdated(value: unknown): boolean {
  if (!isObject(value)) {
    return true;
  }
  const { version } = value;
  return typeof version !== "number" || version < RECORD_VERSION;
}

/**
 * Opens the IndexedDB database `name`, creating its store of saves, and
 * deletes the records of an earlier version than {@link RECORD_VERSION}.
 * The index `attempt` reaches every record of an attempt; the index
 * `order` reaches those whose order is a key, in that order. `closed`
 * is called when the connection closes: for a page that opens the database
 * at a later version, or by the browser, as when its storage fails or is
 * cleared.
 */
async function openDatabase(
  name: string,
  closed: () => void,
): Promise<IDBDatabase> {
  const database = await new Promise<IDBDatabase>((resolve, reject) => {
    const opening = indexedDB.open(name, 1);
    opening.onupgradeneeded = () => {
      const saves = opening.result.createObjectStore("saves", {
        keyPath: "id",
      });
      saves.createIndex("attempt", "attempt");
      saves.createIndex("order", ["attempt", "order"]);
    };
    opening.onsuccess = () => {
      resolve(opening.result);
    };
    opening.onerror = () => {
      reject(opening.error ?? new Error(`IndexedDB ${name} cannot be opened`));
    };
  });
  database.onversionchange = () => {
    database.close();
    closed();
  };
  database.onclose = closed;
  const transaction = database.transaction("saves", "readwrite");
  deleteEach(transaction.objectStore("saves").openCursor(), isOutdated);
  try {
    await committed(transaction);
  } catch (error) {
    database.close();
    throw error;
  }
  return database;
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
    deleting.onsuccess = () => {
      resolve();
    };
    deleting.onerror = () => {
      reject(deleting.error ?? new Error(`${name} cannot be deleted`));
    };
  });
}

/**
 * Holds saves in IndexedDB, where they survive the page being closed. Each
 * save is a record whose form has a version. The first request to the
 * store opens the database and deletes the records of an earlier version;
 * a request rejects when the database cannot be opened, and the next one
 * opens it again, as it does after the connection closes. `list` counts a record it cannot read, such as one of a later
 * version, as unreadable, leaving it held.
 */
export function indexedDbStore(name = DEFAULT_DATABASE_NAME): SaveStore {
  let database: Promise<IDBDatabase> | undefined;
  const run = async <T>(
    mode: IDBTransactionMode,
    request: (saves: IDBObjectStore) => IDBRequest<T>,
  ): Promise<T> => {
    database ??= openDatabase(name, () => {
      database = undefined;
    }).catch((error: unknown) => {
      database = undefined;
      throw error;
    });
    const transaction = (await database).transaction("saves", mode);
    const pending = request(transaction.objectStore("saves"));
    await committed(transaction);
    return pending.result;
  };
  return {
    async put(save) {
      await run("readwrite", (saves) => {
        const writing = saves.put({ version: RECORD_VERSION, ...save });
        // Without this, the transaction commits once the request's event is
        // handled, which a page that is being left does not live to do.
        saves.transaction.commit();
        return writing;
      });
    },
    async delete(id) {
      await run("readwrite", (saves) => saves.delete(id));
    },
    async list(attempt) {
      let counting: IDBRequest<number> | undefined;
      const records = await run("readonly", (saves) => {
        counting = saves.index("attempt").count(attempt);
        return saves
          .index("order")
          .getAll(
            IDBKeyRange.bound([attempt, -Infinity], [attempt, Infinity]),
            MAX_RECORDS_READ,
          ) as IDBRequest<unknown[]>;
      });
      const held = records
        .map((record) => fromRecord(record, attempt))
        .filter((save) => save !== undefined);
      return {
        saves: held,
        unreadable: (counting?.result ?? records.length) - held.length,
      };
    },
    async clear(attempt) {
      await run("readwrite", (saves) => {
        const cursoring = saves.index("attempt").openCursor(attempt);
        deleteEach(cursoring, () => true);
        return cursoring;
      });
    },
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
  return {
    put(save) {
      held.set(save.id, save);
      return Promise.resolve();
    },
    delete(id) {
      held.delete(id);
      return Promise.resolve();
    },
    list(attempt) {
      return Promise.resolve({
        saves: [...held.values()]
          .filter((save) => save.attempt === attempt)
          .sort((first, second) => first.order - second.order),
        unreadable: 0,
      });
    },
    clear(attempt) {
      for (const save of held.values()) {
        if (save.attempt === attempt) {
          held.delete(save.id);
        }
      }
      return Promise.resolve();
    },
  };
}
