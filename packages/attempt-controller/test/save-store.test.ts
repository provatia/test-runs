import type {
  AttemptId,
  ItemKey,
  ResponseId,
  SaveId,
} from "@provatia/kernel-client";
import { storedSaves } from "@provatia/player-testing/indexed-db";
import { describe, expect, inject, onTestFinished, test, vi } from "vitest";

import {
  forgetHeldResponses,
  type HeldSave,
  indexedDbStore,
  memoryStore,
} from "../src/save-store.ts";

const SAVE: HeldSave = {
  id: "4f1c2a9be07d43c58a6e1d2f3b4c5d6e" as SaveId,
  attempt: "att_06hzp1s9q4d4m8qz7v3d5r8tvw" as AttemptId,
  item: "I1" as ItemKey,
  response: "RESPONSE" as ResponseId,
  value: { base: { identifier: "ChoiceB" } },
  replaces: { base: null },
  order: 0,
};

/** A database name of the test's own, starting with `subject`. */
function databaseName(subject: string): string {
  return `${subject}-${crypto.randomUUID()}`;
}

/** Removes {@link SAVE}, and leaves any other. */
const withoutThatSave = (save: HeldSave) =>
  save.id === SAVE.id ? undefined : save;

/** `save`, given in the place of {@link SAVE}. */
const afterThatSave = (save: HeldSave) => ({ ...save, replaces: SAVE.value });

test("a save put in memory is listed for its attempt, as it was last changed, until it is removed or its attempt cleared", async () => {
  const store = memoryStore();
  const later = { ...SAVE, id: "0".repeat(32) as SaveId, order: 1 };
  const other = {
    ...SAVE,
    id: "f".repeat(32) as SaveId,
    attempt: "att_06hzp1s9q4d4m8qz7v3d5r8tvx" as AttemptId,
  };
  await store.put(SAVE);
  await store.put(later);
  await store.put(other);
  expect(await store.list(SAVE.attempt)).toEqual({
    saves: [SAVE, later],
    unreadable: 0,
  });
  await store.update(SAVE.attempt, withoutThatSave);
  await store.update(SAVE.attempt, afterThatSave);
  expect(await store.list(SAVE.attempt)).toEqual({
    saves: [afterThatSave(later)],
    unreadable: 0,
  });
  await store.clear(SAVE.attempt);
  expect(await store.list(SAVE.attempt)).toEqual({ saves: [], unreadable: 0 });
  expect(await store.list(other.attempt)).toEqual({
    saves: [other],
    unreadable: 0,
  });
});

describe.runIf(inject("environment") === "browser")("IndexedDB", () => {
  /** player/attempt-controller#Power lost while offline */
  test("a save is put, changed, and cleared by transactions that end once the storage of the device has it", async () => {
    const opening = vi.spyOn(IDBDatabase.prototype, "transaction");
    onTestFinished(() => opening.mockRestore());
    const store = indexedDbStore(databaseName("durable"));
    await store.put(SAVE);
    await store.update(SAVE.attempt, afterThatSave);
    await store.clear(SAVE.attempt);
    expect(
      opening.mock.results.map(
        ({ value }) => (value as IDBTransaction).durability,
      ),
    ).toEqual(["strict", "strict", "strict"]);
  });

  /** player/attempt-controller#Responses of an attempt continued on another computer */
  test("forgetting the held responses removes those of every attempt from the device, also while a store holds them open", async () => {
    const name = databaseName("forgotten");
    const store = indexedDbStore(name);
    const other = {
      ...SAVE,
      id: "f".repeat(32) as SaveId,
      attempt: "att_06hzp1s9q4d4m8qz7v3d5r8tvx" as AttemptId,
    };
    await store.put(SAVE);
    await store.put(other);
    await forgetHeldResponses(name);
    expect(
      (await indexedDB.databases()).map((database) => database.name),
    ).not.toContain(name);
    expect(await indexedDbStore(name).list(SAVE.attempt)).toEqual({
      saves: [],
      unreadable: 0,
    });
  });

  test("a save put is listed for its attempt, as it was last changed, until it is removed", async () => {
    const store = indexedDbStore(databaseName("round-trip"));
    const later = {
      ...SAVE,
      id: "5".repeat(32) as SaveId,
      response: "GRAPH" as ResponseId,
      value: { base: { integer: 3 } },
      state: '{"points":3}',
      order: 1,
    };
    await store.put(later);
    await store.put(SAVE);
    await store.put({
      ...SAVE,
      id: "f".repeat(32) as SaveId,
      attempt: "att_06hzp1s9q4d4m8qz7v3d5r8tvx" as AttemptId,
    });
    expect(await store.list(SAVE.attempt)).toEqual({
      saves: [SAVE, later],
      unreadable: 0,
    });
    await store.update(SAVE.attempt, withoutThatSave);
    await store.update(SAVE.attempt, afterThatSave);
    expect(await store.list(SAVE.attempt)).toEqual({
      saves: [afterThatSave(later)],
      unreadable: 0,
    });
  });

  /** player/attempt-controller#Page that ends before its store answers */
  test("a save whose page is gone before the database has taken it is listed, changed, removed, and forgotten as any other", async () => {
    const name = databaseName("left");
    const leave = (save: HeldSave) => {
      // The page does not live to hear of the opening.
      const opening = vi
        .spyOn(indexedDB, "open")
        .mockReturnValueOnce({} as IDBOpenDBRequest);
      void indexedDbStore(name).put(save);
      opening.mockRestore();
    };
    const later = { ...SAVE, id: "0".repeat(32) as SaveId, order: 1 };
    leave(SAVE);
    leave(later);
    const store = indexedDbStore(name);
    const held = async () => {
      const { saves } = await store.list(SAVE.attempt);
      return saves.toSorted((one, other) => one.order - other.order);
    };
    expect(await held()).toEqual([SAVE, later]);
    await store.update(SAVE.attempt, withoutThatSave);
    await store.update(SAVE.attempt, afterThatSave);
    expect(await held()).toEqual([afterThatSave(later)]);
    await store.clear(SAVE.attempt);
    expect(await held()).toEqual([]);
    leave(SAVE);
    await forgetHeldResponses(name);
    expect(await held()).toEqual([]);
  });

  test("a save that the database has taken or refused is held nowhere beside it", async () => {
    const name = databaseName("beside");
    const store = indexedDbStore(name);
    const beside = () =>
      Object.keys(localStorage).filter((key) => key.startsWith(name));
    const writing = store.put(SAVE);
    expect(beside()).toHaveLength(1);
    await writing;
    expect(beside()).toEqual([]);
    const refused = { ...SAVE, id: undefined as unknown as SaveId };
    await expect(store.put(refused)).rejects.toMatchObject({
      name: "DataError",
    });
    expect(beside()).toEqual([]);
  });

  test("a save is held as a record of version 1", async () => {
    const name = databaseName("record");
    await indexedDbStore(name).put({ ...SAVE, state: "plotted:3" });
    const records = await storedSaves({ database: name });
    expect(records.map((record) => JSON.stringify(record))).toEqual([
      '{"version":1,"id":"4f1c2a9be07d43c58a6e1d2f3b4c5d6e","attempt":"att_06hzp1s9q4d4m8qz7v3d5r8tvw","item":"I1","response":"RESPONSE","value":{"base":{"identifier":"ChoiceB"}},"replaces":{"base":null},"order":0,"state":"plotted:3"}',
    ]);
  });

  /** player/attempt-controller#Responses in a form of a later version */
  test("records of a later version stay held and are counted as unreadable", async () => {
    const name = databaseName("later-version");
    await indexedDbStore(name).put(SAVE);
    const [record] = (await storedSaves({ database: name })) as Record<
      string,
      unknown
    >[];
    const later = { ...record, id: "1".repeat(32), version: 2, order: 1 };
    await storedSaves({ database: name, put: [later] });
    const store = indexedDbStore(name);
    expect(await store.list(SAVE.attempt)).toEqual({
      saves: [SAVE],
      unreadable: 1,
    });
    expect(await storedSaves({ database: name })).toEqual([later, record]);
    await store.update(SAVE.attempt, () => undefined);
    expect(await storedSaves({ database: name })).toEqual([later]);
  });

  test("a store closes its database for a page that opens it at a later version, and opens it again at its next request", async () => {
    const name = databaseName("upgraded");
    const store = indexedDbStore(name);
    await store.put(SAVE);
    const upgraded = await new Promise<IDBDatabase>((resolve, reject) => {
      const opening = indexedDB.open(name, 2);
      opening.onsuccess = () => resolve(opening.result);
      opening.onerror = () => {
        reject(opening.error ?? new Error("the upgrade cannot open"));
      };
    });
    upgraded.close();
    // The store opens the database again at version 1, which is refused
    // against a database at version 2.
    await expect(store.list(SAVE.attempt)).rejects.toMatchObject({
      name: "VersionError",
    });
  });

  test("a store whose connection the browser closes opens the database again at its next request", async () => {
    const opening = vi.spyOn(indexedDB, "open");
    const store = indexedDbStore(databaseName("closed-by-browser"));
    await store.put(SAVE);
    const { result: connection } = opening.mock.results[0]
      ?.value as IDBOpenDBRequest;
    opening.mockRestore();
    // As a browser does when its storage fails or is cleared.
    connection.close();
    connection.dispatchEvent(new Event("close"));
    expect(await store.list(SAVE.attempt)).toEqual({
      saves: [SAVE],
      unreadable: 0,
    });
  });

  test("clearing an attempt deletes every record held for it and no other", async () => {
    const name = databaseName("cleared");
    const store = indexedDbStore(name);
    const other = {
      ...SAVE,
      id: "f".repeat(32) as SaveId,
      attempt: "att_06hzp1s9q4d4m8qz7v3d5r8tvx" as AttemptId,
    };
    await store.put(SAVE);
    await store.put({ ...SAVE, id: "0".repeat(32) as SaveId, order: 1 });
    await store.put(other);
    const [record] = (await storedSaves({ database: name })) as Record<
      string,
      unknown
    >[];
    await storedSaves({
      database: name,
      put: [{ ...record, id: "1".repeat(32), order: -1 }],
    });
    await store.clear(SAVE.attempt);
    expect(await store.list(SAVE.attempt)).toEqual({
      saves: [],
      unreadable: 0,
    });
    expect(await store.list(other.attempt)).toEqual({
      saves: [other],
      unreadable: 0,
    });
  });

  test("a write whose transaction is aborted after its request succeeded is rejected", async () => {
    // Each write's transaction is aborted once its request succeeds, as
    // when committing it exceeds the device's quota: no error event
    // precedes the abort. One told to commit can be aborted no more.
    const committing = vi
      .spyOn(IDBTransaction.prototype, "commit")
      .mockImplementation(() => undefined);
    const put = Object.getOwnPropertyDescriptor(IDBObjectStore.prototype, "put")
      ?.value as IDBObjectStore["put"];
    IDBObjectStore.prototype.put = function (
      this: IDBObjectStore,
      ...values: Parameters<IDBObjectStore["put"]>
    ) {
      const request = put.apply(this, values);
      request.addEventListener("success", () => this.transaction.abort());
      return request;
    };
    try {
      await expect(
        indexedDbStore(databaseName("aborted-write")).put(SAVE),
      ).rejects.toThrow("did not commit");
    } finally {
      IDBObjectStore.prototype.put = put;
      committing.mockRestore();
    }
  });

  test("a store opens its database at its first request, which rejects when the database cannot be opened, and at the next one again", async () => {
    const failure = new DOMException("the disk is full", "QuotaExceededError");
    const opening = vi.spyOn(indexedDB, "open").mockImplementationOnce(() => {
      const request = { error: failure } as unknown as IDBOpenDBRequest;
      setTimeout(() => {
        request.onerror?.call(request, new Event("error"));
      });
      return request;
    });
    try {
      const store = indexedDbStore(databaseName("unopenable"));
      expect(opening).not.toHaveBeenCalled();
      await expect(store.put(SAVE)).rejects.toBe(failure);
      await store.put(SAVE);
      expect(await store.list(SAVE.attempt)).toEqual({
        saves: [SAVE],
        unreadable: 0,
      });
    } finally {
      opening.mockRestore();
    }
  });
});
