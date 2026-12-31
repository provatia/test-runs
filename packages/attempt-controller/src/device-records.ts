/** Runs `request` in a transaction of a store, and gives what it gave. */
export type RunRequest = <T>(
  mode: IDBTransactionMode,
  request: (records: IDBObjectStore) => IDBRequest<T>,
) => Promise<T>;

/**
 * The requests to the store `store` of the IndexedDB database `name`, whose
 * records an `id` names, and an index reaches by their `attempt`. A request
 * resolves once its transaction has committed, by which a write is on the
 * device's storage: without the durability `strict`, a browser may say so once
 * the operating system has it in memory (Indexed Database API 3.0,
 * `IDBTransactionDurability`). The first opens the database, and so does the
 * next one after it could not be opened, or was closed: for a page that opens
 * it at a later version, or by the browser, as when its storage fails or is
 * cleared.
 */
export function deviceRecords(name: string, store: string): RunRequest {
  let database: Promise<IDBDatabase> | undefined;
  const closed = () => {
    database = undefined;
  };
  const open = async () => {
    const opening = indexedDB.open(name, 1);
    opening.onupgradeneeded = () => {
      opening.result
        .createObjectStore(store, { keyPath: "id" })
        .createIndex("attempt", "attempt");
    };
    await new Promise<void>((resolve, reject) => {
      opening.onsuccess = () => resolve();
      opening.onerror = () => {
        reject(
          opening.error ?? new Error(`IndexedDB ${name} cannot be opened`),
        );
      };
    });
    const opened = opening.result;
    opened.onversionchange = () => {
      opened.close();
      closed();
    };
    opened.onclose = closed;
    return opened;
  };
  return async (mode, request) => {
    database ??= open().catch((error: unknown) => {
      closed();
      throw error;
    });
    const transaction = (await database).transaction(store, mode, {
      durability: "strict",
    });
    const pending = request(transaction.objectStore(store));
    await new Promise<void>((resolve, reject) => {
      transaction.oncomplete = () => resolve();
      // As a request failed, or though each succeeded, as when the device's
      // quota is exceeded.
      transaction.onabort = () => {
        reject(
          transaction.error ?? new Error(`IndexedDB ${name} did not commit`),
        );
      };
    });
    return pending.result;
  };
}

/**
 * Has the transaction of `writing` commit at once. It commits otherwise once
 * the event of its request is handled, which a page that is being left does
 * not live to do.
 */
export function commitAtOnce<T extends IDBRequest>(writing: T): T {
  writing.transaction?.commit();
  return writing;
}
