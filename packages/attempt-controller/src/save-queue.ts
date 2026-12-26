import type {
  AttemptId,
  ItemKey,
  ResponseId,
  SaveId,
} from "@provatia/kernel-client";

import { UnreadableSavesError } from "./errors.js";
import { fileMember } from "./file-response.js";
import type { HeldSave, HeldSaves, SaveStore } from "./save-store.js";
import type { SaveState, Snapshot } from "./snapshot.js";
import { StoreWait } from "./store-wait.js";

/** A version of an answer that is not settled, and what has become of it. */
export interface Version {
  save: HeldSave;
  /** Whether an earlier page held it, which may have sent it. */
  readonly isFromEarlierPage?: boolean;
  /** Its writing to the device, which it is sent after. */
  writing?: Promise<unknown>;
  /** Whether the device's store did not take it. */
  isUnstored?: boolean;
  /** Whether it is no longer sent while the attempt is open. */
  isUnsent?: boolean;
}

/** What the candidate answers by one interaction. */
export interface Answer {
  readonly item: ItemKey;
  readonly response: ResponseId;
  /** The order of the version given last. */
  order: number;
  /** How far that version has come. */
  state: SaveState;
  /** Whether the kernel refused the response last given. */
  isRefused?: boolean;
  /** The versions not settled, in the order they were given. */
  versions: readonly Version[];
}

/** A new save identifier: 128 random bits in hexadecimal. */
export function saveIdentifier(): SaveId {
  return Array.from(crypto.getRandomValues(new Uint8Array(16)), (byte) =>
    byte.toString(16).padStart(2, "0"),
  ).join("") as SaveId;
}

/** `save` with its identifier, by which the kernel knows it, and no answer. */
export function emptied(save: HeldSave): HeldSave {
  return { ...save, value: { base: null }, state: undefined };
}

/**
 * The version of `answer` to send: the newest, but for those no longer sent.
 * The kernel keeps the last it takes, so that those before the newest would
 * only keep it waiting. A state that another page gave alone takes the place of
 * no response, and waits for one before it.
 */
export function newest({ versions }: Answer): Version | undefined {
  const sent = versions.filter(({ isUnsent }) => !isUnsent);
  return sent.findLast(({ save }) => save.value !== undefined) ?? sent.at(-1);
}

/**
 * The answers of an attempt, each with its versions from the moment one is
 * given until the kernel acknowledges or refuses it, or takes a later one,
 * held in memory and in the device's store. A failure of the store, or its
 * silence, is reported and stops no save: the kernel, not the device, decides
 * whether a response is saved.
 */
export class SaveQueue {
  /** The answers given, in the order of their first versions. */
  readonly answers: Answer[] = [];
  readonly #attempt: AttemptId;
  readonly #store: SaveStore;
  readonly #onChange: (change?: Partial<Snapshot>) => void;
  /** What was removed from the store before it has listed its saves. */
  #removed: ((save: HeldSave) => boolean)[] | undefined = [];
  /** The items that still take an answer, once the kernel has told which. */
  #open: readonly ItemKey[] | undefined;
  readonly #wait: StoreWait;

  /**
   * Holds the saves of `attempt` in `store`. `onChange` is told as they change
   * by themselves, and of a failure of the store.
   */
  constructor(
    attempt: AttemptId,
    store: SaveStore,
    onChange: (change?: Partial<Snapshot>) => void,
  ) {
    this.#attempt = attempt;
    this.#store = store;
    this.#onChange = onChange;
    this.#wait = new StoreWait((failure) => onChange({ failure }));
  }

  /**
   * Takes up the saves the store holds from before the attempt was opened.
   * Where it lists them only after the wait for it, `onLate` is called then.
   */
  async load(onLate: () => void): Promise<void> {
    const listing = this.#store.list(this.#attempt).then((listed) => {
      this.#takeUp(listed);
    });
    if (!(await this.#isDone(listing))) {
      listing.then(onLate, () => undefined);
    }
  }

  /** What a snapshot with `item` on screen shows of the saves. */
  shown(item: ItemKey | undefined) {
    const { answers } = this;
    const waiting = answers.flatMap(({ versions }) => versions);
    const unsent = answers.filter(({ order, versions }) =>
      versions.some(({ save, isUnsent }) => isUnsent && save.order === order),
    );
    return {
      saves: Object.fromEntries(
        answers
          .filter((answer) => answer.item === item)
          .map(({ response, state }) => [response, state]),
      ),
      isHolding: waiting.length > 0,
      hasUnstored: waiting.some(({ isUnstored }) => isUnstored),
      unsentItems: [...new Set(unsent.map((answer) => answer.item))],
      hasRefused: answers.some(({ state }) => state === "refused"),
    } satisfies Partial<Snapshot>;
  }

  /** The versions held whose response is a file. */
  get files(): readonly Version[] {
    return this.answers
      .flatMap(({ versions }) => versions)
      .filter(({ save }) => fileMember(save.value, "data") !== undefined);
  }

  /**
   * Takes `given` as a version of its answer, and writes it to the store,
   * unless `isKept` is false; it is held once that succeeds.
   */
  give(
    given: Omit<HeldSave, "id" | "attempt" | "order">,
    isKept: boolean,
  ): Answer {
    const save = {
      ...given,
      // A state given alone takes the place of the version before it, whose
      // response it carries until the kernel holds that.
      value: given.value ?? this.#answerOf(given).versions.at(-1)?.save.value,
      id: saveIdentifier(),
      attempt: this.#attempt,
      // The time orders the saves of two pages that share the store; two
      // given within a millisecond, or after the clock is set back, follow
      // the page's own order.
      order: Math.max(
        Date.now(),
        ...this.answers.map(({ order }) => order + 1),
      ),
    };
    const version: Version = { save };
    const answer = this.#add(version, "accepted");
    if (isKept) {
      const writing = this.#isDone(this.#store.put(save));
      version.writing = writing;
      void writing.then((isStored) => {
        version.isUnstored = !isStored;
        if (isStored) {
          this.#mark(answer, save, "held");
        }
        this.#onChange();
      });
    }
    return answer;
  }

  /**
   * Leaves `version` held and unsent, for the candidate to give its answer
   * again, until the attempt is next opened or its item takes no answer any
   * more.
   */
  stopSending(version: Version): void {
    version.isUnsent = true;
    this.#giveUpClosed();
  }

  /** Notes that the items `open` alone still take an answer. */
  keepOpen(open: readonly ItemKey[]): void {
    this.#open = open;
    this.#giveUpClosed();
  }

  /**
   * Removes `version` of `answer`, which the kernel acknowledged or refused,
   * and, `withOlder`, those given before it in any page of the device: they
   * would take the place of one acknowledged, and an item that takes no answer
   * takes none of them either. With a state given alone goes no response.
   */
  async settle(
    answer: Answer,
    version: Version,
    state: "saved" | "refused",
    withOlder = state === "saved",
  ): Promise<void> {
    const { id, item, response, value, order } = version.save;
    // Where the store never lists its saves, `isSettled` is kept for good, and
    // so without the value.
    const isState = value === undefined;
    const isSettled = (held: HeldSave) =>
      held.id === id ||
      (withOlder &&
        held.item === item &&
        held.response === response &&
        held.order < order &&
        (!isState || held.value === undefined));
    // Before the store, so that clear() writes nothing of one settled there.
    answer.versions = answer.versions.filter((other) => !isSettled(other.save));
    this.#mark(answer, version.save, state);
    this.#removed?.push(isSettled);
    await this.#isDone(this.#store.delete(this.#attempt, isSettled));
  }

  /**
   * Removes what the store holds for the attempt, once it is completed. The
   * newest version of each answer, if any is not settled, leaves its
   * identifier, by which the attempt opened again learns whether the kernel
   * took it.
   */
  async clear(): Promise<void> {
    await this.#isDone(this.#store.clear(this.#attempt));
    for (const { versions } of this.answers) {
      const newest = versions.at(-1);
      if (newest !== undefined) {
        await this.#isDone(this.#store.put(emptied(newest.save)));
      }
    }
  }

  /** Takes up the saves listed, but for those removed since they were read. */
  #takeUp({ saves, unreadable }: HeldSaves): void {
    for (const save of saves) {
      if (!this.#removed?.some((isSettled) => isSettled(save))) {
        this.#add({ save, isFromEarlierPage: true }, "held");
      }
    }
    this.#removed = undefined;
    if (unreadable > 0) {
      this.#onChange({ failure: new UnreadableSavesError(unreadable) });
    }
  }

  /**
   * Removes, as refused, the versions no longer sent to an item that takes no
   * answer any more: held, they would keep the attempt from ending.
   */
  #giveUpClosed(): void {
    for (const answer of this.answers) {
      for (const version of answer.versions) {
        if (version.isUnsent && this.#open?.includes(answer.item) === false) {
          void this.settle(answer, version, "refused");
          this.#onChange();
        }
      }
    }
  }

  #answerOf({ item, response }: Pick<HeldSave, "item" | "response">): Answer {
    let answer = this.answers.find(
      (other) => other.item === item && other.response === response,
    );
    if (answer === undefined) {
      answer = { item, response, order: 0, state: "accepted", versions: [] };
      this.answers.push(answer);
    }
    return answer;
  }

  #add(version: Version, state: SaveState): Answer {
    const answer = this.#answerOf(version.save);
    answer.versions = [...answer.versions, version].toSorted(
      (one, other) => one.save.order - other.save.order,
    );
    answer.order = Math.max(answer.order, version.save.order);
    this.#mark(answer, version.save, state);
    return answer;
  }

  /**
   * Notes how far a save has come, if no later version of `answer` is given. A
   * state given alone leaves a response before it refused.
   */
  #mark(answer: Answer, { value, order }: HeldSave, state: SaveState): void {
    if (order === answer.order && (value !== undefined || !answer.isRefused)) {
      answer.state = state;
      answer.isRefused = value !== undefined && state === "refused";
    }
  }

  /** Whether the store has done `request` in time. */
  async #isDone(request: Promise<void>): Promise<boolean> {
    return (await this.#wait.answer(request.then(() => true))) ?? false;
  }
}
