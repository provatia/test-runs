import type { ItemKey } from "@provatia/kernel-client";

/**
 * An operation on the item on screen was asked for when none is: the
 * attempt is completed, or was opened while suspended and has not resumed.
 */
export class NoItemOnScreenError extends Error {
  override readonly name = "NoItemOnScreenError";

  constructor() {
    super("no item is on screen");
  }
}

/**
 * A play was given for an item other than the one on screen, as when an
 * interaction of the item the candidate left reports late, or a response or a
 * comment for an item that has not been shown.
 */
export class OtherItemOnScreenError extends Error {
  override readonly name = "OtherItemOnScreenError";

  /** The item the response, the play, or the comment was given for. */
  readonly item: ItemKey;

  constructor(item: ItemKey, shown: ItemKey) {
    super(`item ${item} is not on screen; item ${shown} is`);
    this.item = item;
  }
}

/**
 * A move, a submission, or the end of the attempt was asked for while a
 * response is held on the device and no longer sent, because an
 * intermediary refused its save, as a proxy refuses an upload larger than
 * it takes: going on would leave the response unsaved. The response given
 * again is sent again.
 */
export class UnsentResponseError extends Error {
  override readonly name = "UnsentResponseError";

  constructor() {
    super("a response is held on the device and no longer sent");
  }
}

/**
 * The controller was closed before the operation ran, or while it ran.
 */
export class ControllerClosedError extends Error {
  override readonly name = "ControllerClosedError";

  constructor() {
    super("the attempt controller is closed");
  }
}

/**
 * The runtime has no IndexedDB, and no store was named for the saves.
 */
export class NoDeviceStoreError extends Error {
  override readonly name = "NoDeviceStoreError";

  constructor() {
    super(
      "this runtime has no IndexedDB: name a store in the options, such as memoryStore()",
    );
  }
}

/**
 * The store on the device did not answer in time. What the candidate gave is
 * sent without it.
 */
export class StoreUnansweredError extends Error {
  override readonly name = "StoreUnansweredError";

  constructor() {
    super("the store on the device did not answer in time");
  }
}

/**
 * The store on the device holds saves for the attempt that it cannot read,
 * such as those a later version of the store wrote. They stay held, and
 * are not sent.
 */
export class UnreadableSavesError extends Error {
  override readonly name = "UnreadableSavesError";

  /** How many saves the store cannot read. */
  readonly count: number;

  constructor(count: number) {
    super(
      `the store on the device holds ${count} saves for the attempt that it cannot read`,
    );
    this.count = count;
  }
}

/**
 * `error`, or an `Error` stating it when it is not one, such as a value
 * a `catch` clause or a rejection gives.
 */
export function asError(error: unknown): Error {
  return error instanceof Error ? error : new Error(String(error));
}
