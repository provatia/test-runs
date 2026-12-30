import { inject } from "vitest";

import {
  indexedDbStore,
  memoryStore,
  type SaveStore,
} from "../src/save-store.ts";
import { inRealTime } from "./clock.ts";

/** Where a project's tests run. */
type Environment = "node" | "browser";

/**
 * A new device store of the environment: an IndexedDB database named after
 * `name` in the browser, and memory in Node.js, which has no storage on the
 * device.
 */
export function storeForEnvironment(name: string): SaveStore {
  if (inject("environment") === "node") {
    return memoryStore();
  }
  const store = indexedDbStore(`${name}-${crypto.randomUUID()}`);
  return {
    put: (save) => inRealTime(store.put(save)),
    update: (attempt, change) => inRealTime(store.update(attempt, change)),
    list: (attempt) => inRealTime(store.list(attempt)),
    clear: (attempt) => inRealTime(store.clear(attempt)),
  };
}

declare module "vitest" {
  export interface ProvidedContext {
    /** Where the tests run: Node.js, without a DOM, or a browser. */
    environment: Environment;
    /** How many sequences of steps a property draws. */
    sequences: number;
  }
}
