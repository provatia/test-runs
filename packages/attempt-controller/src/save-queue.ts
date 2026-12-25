import type {
  AttemptId,
  ItemKey,
  ResponseId,
  SaveId,
} from "@provatia/kernel-client";

import { UnreadableSavesError } from "./errors.js";
import type { HeldSave, HeldSaves, SaveStore } from "./save-store.js";
import type { SaveState } from "./snapshot.js";
import { StoreWait } from "./store-wait.js";

/** The save last given for a response, and how far it has come. */
interface LatestSave {
  readonly id: SaveId;
  readonly state: SaveState;
}

/** What the candidate answers: a save without its identity. */
export type Answer = Pick<HeldSave, "item" | "response" | "value" | "state">;

/** A new save identifier: 128 random bits in hexadecimal. */
export function saveIdentifier(): SaveId {
  return Array.from(crypto.getRandomValues(new Uint8Array(16)), (byte) =>
    byte.toString(16).padStart(2, "0"),
  ).join("") as SaveId;
}

/**
 * The saves of an attempt from the moment each is given until the kernel
 * acknowledges or refuses it, held in memory and in the device's store. A
 * failure of the store, or its silence, is reported and stops no save: the
 * kernel, not the device, decides whether a response is saved.
 */
export class SaveQueue {
  readonly #attempt: AttemptId;
  readonly #store: SaveStore;
  readonly #onFailure: (failure: Error) => void;
  /** The saves not settled, in the order they were given. */
  readonly #unsettled = new Map<SaveId, HeldSave>();
  /** Those of them the device's store did not take. */
  readonly #unstored = new Set<SaveId>();
  /** Those no longer sent while the attempt is open. */
  readonly #unsent = new Set<SaveId>();
  readonly #latest = new Map<ItemKey, Map<ResponseId, LatestSave>>();
  #lastOrder = 0;
  readonly #wait: StoreWait;

  constructor(
    attempt: AttemptId,
    store: SaveStore,
    onFailure: (failure: Error) => void,
  ) {
    this.#attempt = attempt;
    this.#store = store;
    this.#onFailure = onFailure;
    this.#wait = new StoreWait(onFailure);
  }

  /**
   * Takes up the saves the store holds from before the attempt was opened.
   * Where it lists them only after the wait for it, `onLate` is given those
   * to send then.
   */
  async load(onLate: (saves: readonly HeldSave[]) => void): Promise<void> {
    const listing = this.#store.list(this.#attempt);
    const listed = await this.#wait.answer(listing);
    if (listed === undefined) {
      listing.then(
        (late) => {
          onLate(this.#takeUp(late));
        },
        () => undefined,
      );
    } else {
      this.#takeUp(listed);
    }
  }

  /** The saves not settled, in the order they were given. */
  get unsettled(): readonly HeldSave[] {
    return [...this.#unsettled.values()];
  }

  /** Whether the device's store did not take one of the saves not settled. */
  get hasUnstored(): boolean {
    return this.#unstored.size > 0;
  }

  /** How far the save last given for each response to `item` has come. */
  states(item: ItemKey | undefined): Record<ResponseId, SaveState> {
    const latest = item === undefined ? undefined : this.#latest.get(item);
    return Object.fromEntries(
      [...(latest ?? [])].map(([response, { state }]) => [response, state]),
    );
  }

  /** Whether no later save of its response has taken the place of `save`. */
  isLatest(save: HeldSave): boolean {
    return this.#latest.get(save.item)?.get(save.response)?.id === save.id;
  }

  /**
   * Whether the save last given for a response to `item`, or to any item
   * when none is named, is no longer sent.
   */
  hasUnsent(item?: ItemKey): boolean {
    return this.unsettled.some(
      (save) =>
        this.#unsent.has(save.id) &&
        (item === undefined || save.item === item) &&
        this.isLatest(save),
    );
  }

  /** Whether the kernel lacks the response last given to some item. */
  get hasRefused(): boolean {
    return [...this.#latest.values()].some((responses) =>
      [...responses.values()].some(({ state }) => state === "refused"),
    );
  }

  /** Takes `answer` as a save of its own, which {@link hold} then holds. */
  give(answer: Answer): HeldSave {
    // The time orders the saves of two pages that share the store; two
    // given within a millisecond, or after the clock is set back, follow
    // the page's own order.
    this.#lastOrder = Math.max(this.#lastOrder + 1, Date.now());
    const save: HeldSave = {
      ...answer,
      id: saveIdentifier(),
      attempt: this.#attempt,
      order: this.#lastOrder,
    };
    this.#add(save, "accepted");
    return save;
  }

  /** Writes `save` to the store; it is held once that succeeds. */
  async hold(save: HeldSave): Promise<void> {
    if (await this.#write(this.#store.put(save))) {
      this.#mark(save, "held");
    } else if (this.#unsettled.has(save.id)) {
      this.#unstored.add(save.id);
    }
  }

  /** Leaves `save` held and unsent until the attempt is next opened. */
  stopSending(save: HeldSave): void {
    this.#unsent.add(save.id);
  }

  /**
   * Removes the saves no longer sent, as refused, but those of the items
   * `open`; whether there was one.
   */
  async giveUpUnsent(open: readonly ItemKey[]): Promise<boolean> {
    const given = this.unsettled.filter(
      ({ id, item }) => this.#unsent.has(id) && !open.includes(item),
    );
    for (const save of given) {
      await this.settle(save, "refused");
    }
    return given.length > 0;
  }

  /**
   * Removes `save`, which the kernel acknowledged or refused, and, once
   * acknowledged, those no longer sent that it took the place of: sent as the
   * attempt opens again, they would take its place in turn.
   */
  async settle(save: HeldSave, state: "saved" | "refused"): Promise<void> {
    const replaced =
      state === "refused"
        ? []
        : this.unsettled.filter(
            ({ id, item, response, order }) =>
              this.#unsent.has(id) &&
              item === save.item &&
              response === save.response &&
              order < save.order,
          );
    const settled = [...replaced, save];
    // Before the store, so that clear() writes nothing of one settled there.
    for (const { id } of settled) {
      this.#unsettled.delete(id);
      this.#unstored.delete(id);
      this.#unsent.delete(id);
    }
    this.#mark(save, state);
    for (const { id } of settled) {
      await this.#write(this.#store.delete(id));
    }
  }

  /**
   * Removes what the store holds for the attempt, once it is completed. Each
   * save not settled leaves its identifier without its answer, by which the
   * attempt opened again learns whether the kernel took it.
   */
  async clear(): Promise<void> {
    await this.#write(this.#store.clear(this.#attempt));
    await Promise.all(
      this.unsettled.map((save) =>
        this.#write(
          this.#store.put({ ...save, value: { base: null }, state: undefined }),
        ),
      ),
    );
  }

  /**
   * Takes up the saves of `listed`, and gives those to send: one whose
   * response the candidate has given again meanwhile would take the place of
   * the later answer, and is left to go once that one is saved.
   */
  #takeUp({ saves, unreadable }: HeldSaves): readonly HeldSave[] {
    const taken: HeldSave[] = [];
    const later = saves.map(({ item, response }) =>
      this.#latest.get(item)?.get(response),
    );
    for (const [at, save] of saves.entries()) {
      if (later[at] === undefined) {
        this.#add(save, "held");
        taken.push(save);
      } else if (later[at].state === "saved") {
        void this.#write(this.#store.delete(save.id));
      } else {
        this.#unsettled.set(save.id, save);
        this.#unsent.add(save.id);
      }
    }
    if (unreadable > 0) {
      this.#onFailure(new UnreadableSavesError(unreadable));
    }
    return taken;
  }

  #add(save: HeldSave, state: SaveState): void {
    this.#lastOrder = Math.max(this.#lastOrder, save.order);
    this.#unsettled.set(save.id, save);
    const latest =
      this.#latest.get(save.item) ?? new Map<ResponseId, LatestSave>();
    latest.set(save.response, { id: save.id, state });
    this.#latest.set(save.item, latest);
  }

  #mark(save: HeldSave, state: SaveState): void {
    if (this.isLatest(save)) {
      this.#latest.get(save.item)?.set(save.response, { id: save.id, state });
    }
  }

  /** Whether `write` to the store succeeded in time. */
  async #write(write: Promise<void>): Promise<boolean> {
    return (await this.#wait.answer(write.then(() => true))) ?? false;
  }
}
