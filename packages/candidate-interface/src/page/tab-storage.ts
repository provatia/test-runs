/**
 * What the tab keeps from page to page: its session storage, or, where the
 * browser refuses a site any storage, the page alone, so that a reload
 * forgets it.
 */
export type TabStorage = Pick<Storage, "getItem" | "removeItem" | "setItem">;

/** Where the tab keeps the entry token and the language chosen. */
export function tabStorage(): TabStorage {
  try {
    return sessionStorage;
  } catch {
    const held = new Map<string, string>();
    return {
      getItem: (key) => held.get(key) ?? null,
      setItem: (key, value) => {
        held.set(key, value);
      },
      removeItem: (key) => {
        held.delete(key);
      },
    };
  }
}
