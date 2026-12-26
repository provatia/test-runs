/**
 * The saves and highlights a page holds in IndexedDB, read as they are
 * stored.
 */

/** What {@link storedSaves} reads, and what it writes first. */
interface StoredSavesRequest {
  /** The store of the database: `saves`, unless it names `highlights`. */
  readonly store?: "saves" | "highlights";
  /**
   * The IndexedDB database, which `@provatia/attempt-controller` created: the
   * one in which it holds what `store` names on a candidate's device, unless a
   * test gave it another. A device keeps the names, so a change of one would
   * lose what it holds.
   */
  readonly database?: string;
  /** Records written to the store as they are, before it is read. */
  readonly put?: readonly unknown[];
}

/**
 * Every record of the store `store` of `database`, once the transaction
 * that writes `put` and reads them has completed; rejects when the
 * database does not exist, cannot be opened, or holds no such store,
 * and leaves a database that does not exist uncreated. It refers to
 * nothing outside itself, so that Playwright's `page.evaluate` can run it
 * in a page.
 */
export function storedSaves({
  store = "saves",
  database = `provatia-${store}`,
  put = [],
}: StoredSavesRequest): Promise<unknown[]> {
  return new Promise((resolve, reject) => {
    const opening = indexedDB.open(database);
    // Opening a database that does not exist creates it; aborting the
    // upgrade that would create it fails the opening instead.
    opening.onupgradeneeded = () => opening.transaction?.abort();
    opening.onerror = () => {
      reject(opening.error ?? new Error(`${database} cannot be opened`));
    };
    opening.onsuccess = () => {
      const opened = opening.result;
      if (!opened.objectStoreNames.contains(store)) {
        opened.close();
        reject(new Error(`${database} holds no store ${store}`));
        return;
      }
      const transaction = opened.transaction(
        store,
        put.length === 0 ? "readonly" : "readwrite",
      );
      const records = transaction.objectStore(store);
      for (const record of put) {
        records.put(record);
      }
      const reading = records.getAll();
      transaction.oncomplete = () => {
        opened.close();
        resolve(reading.result);
      };
      // An aborted transaction fires `abort` after any `error`, so this one
      // handler reports both.
      transaction.onabort = () => {
        opened.close();
        reject(transaction.error ?? new Error("the transaction was aborted"));
      };
    };
  });
}
