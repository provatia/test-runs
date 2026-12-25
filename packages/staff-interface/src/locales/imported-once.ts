/** What loads as it is first needed: strings, and parts of the interface. */
import { use } from "react";

/** A part of the interface whose code did not load. */
export class PartLoadError extends Error {
  override readonly name = "PartLoadError";
}

/** What is imported once, however often it is asked for. */
export interface ImportedOnce<Value> {
  /** What was imported, which a component that shows it waits for. */
  readonly use: () => Value;
  /** Imports it, again where it failed before it was to be shown. */
  readonly begin: () => Promise<Value>;
}

/** What `load` imports, once. */
export function importedOnce<Value>(
  load: () => Promise<Value>,
): ImportedOnce<Value> {
  let importing: Promise<Value> | undefined;
  // What a component waits for stays the same promise, as React asks.
  let awaited: Promise<Value> | undefined;
  const begin = () => {
    if (importing === undefined) {
      const begun: Promise<Value> = load().then(
        (value) => {
          // React gives what is marked so at once, and reveals what
          // suspended no sooner than 300 ms after it did.
          void Object.assign(begun, { status: "fulfilled", value });
          return value;
        },
        (cause: unknown) => {
          importing = undefined;
          throw new PartLoadError("a part of the interface did not load", {
            cause,
          });
        },
      );
      importing = begun;
    }
    return importing;
  };
  return { begin, use: () => use((awaited ??= begin())) };
}
