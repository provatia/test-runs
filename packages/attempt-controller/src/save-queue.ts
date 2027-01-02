import type {
  AttemptId,
  ItemKey,
  QtiValue,
  ResponseId,
  SaveId,
} from "@provatia/kernel-client";

import { UnreadableSavesError } from "./errors.js";
import { fileMember } from "./file-response.js";
import type { HeldSave, HeldSaves, SaveStore } from "./save-store.js";
import type { SaveState, Snapshot } from "./snapshot.js";
import { StoreWait } from "./store-wait.js";

/**
 * How long an answer waits until the candidate may have given another on
 * another device meanwhile. Chosen: nobody changes devices, comes to the same
 * question, and answers it there in less.
 */
const LATE_MILLISECONDS = 10_000;

/**
 * How long the device's store may take to write an answer before the answer
 * counts as one that it did not take, until it answers. Chosen: a write takes 1
 * to 2 ms, and nobody closes the page over what it says of the answers in less.
 */
const WRITING_MILLISECONDS = 1000;

/** A version of an answer that is not settled, and what has become of it. */
export interface Version {
  save: HeldSave;
  /** Whether an earlier page held it, which may have sent it. */
  readonly isFromEarlierPage?: boolean;
  /**
   * The versions that stood beside it in the queue it was taken over from, one
   * of which another page of the device may have sent since.
   */
  readonly beside?: readonly HeldSave[];
  /** Its writing to the device, which it is sent after. */
  writing?: Promise<unknown>;
  /** Whether the device's store did not take it, or has not in time. */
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
  /** That of the response given last, none where only states were given. */
  responseOrder?: number;
  /** How far that response has come. */
  state: SaveState;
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
  return { ...save, value: undefined, state: undefined, replaces: undefined };
}

/** Whether `save` holds a state that was given without a response. */
function isStateAlone({ value, state }: HeldSave): boolean {
  return value === undefined && state !== undefined;
}

/** Those of `versions` that hold a response, and not a state alone. */
export function responsesOf(versions: readonly Version[]): readonly Version[] {
  return versions.filter(({ save }) => !isStateAlone(save));
}

/**
 * The version of `answer` to send: the newest, but for those no longer sent.
 * The kernel keeps the last it takes, so that those before the newest would
 * only keep it waiting. A state that another page gave alone takes the place of
 * no response, and waits for one before it.
 */
export function newest({ versions }: Answer): Version | undefined {
  const sent = versions.filter(({ isUnsent }) => !isUnsent);
  return responsesOf(sent).at(-1) ?? sent.at(-1);
}

/**
 * Whether `answer` has waited so long, or since an earlier page, that the
 * candidate may have given another on another device meanwhile. It is as old as
 * its first response: a text goes on from the one before it, and nothing from a
 * state given alone, which is as old as itself where there is no response.
 */
export function isLate({ versions }: Answer): boolean {
  const first = responsesOf(versions)[0] ?? versions[0];
  return (
    first !== undefined &&
    (first.isFromEarlierPage === true ||
      Date.now() - first.save.order > LATE_MILLISECONDS)
  );
}

/**
 * Tells which held saves go with `save`, once the kernel has taken or refused
 * it: itself and, `withOlder`, those given before it in any page of the device,
 * but with a state given alone no response. It holds nothing of the answer, as
 * the queue keeps it for good where the store never lists its saves.
 */
function goingWith(
  save: HeldSave,
  withOlder: boolean,
): (held: HeldSave) => boolean {
  const { id, item, response, order } = save;
  const isState = isStateAlone(save);
  return (held) =>
    held.id === id ||
    (withOlder &&
      held.item === item &&
      held.response === response &&
      held.order < order &&
      (!isState || isStateAlone(held)));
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
  /** The items that may still take an answer, once the kernel has told which. */
  #open: readonly ItemKey[] | undefined;
  /** Those that the kernel has refused one for, as they take none any more. */
  readonly #closed = new Set<ItemKey>();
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

  /**
   * What a snapshot with `item` on screen shows of the saves: nothing of a
   * state given alone, which is no answer of the candidate's.
   */
  shown(item: ItemKey | undefined) {
    const { answers } = this;
    const waiting = answers.flatMap(({ versions }) => responsesOf(versions));
    const unsent = answers.filter(({ responseOrder, versions }) =>
      versions.some(
        ({ save, isUnsent }) => isUnsent && save.order === responseOrder,
      ),
    );
    const refused = answers.filter(({ state }) => state === "refused");
    return {
      saves: Object.fromEntries(
        answers
          .filter(
            (answer) =>
              answer.item === item && answer.responseOrder !== undefined,
          )
          .map(({ response, state }) => [response, state]),
      ),
      isHolding: waiting.length > 0,
      hasUnstored: waiting.some(({ isUnstored }) => isUnstored),
      unsentItems: [...new Set(unsent.map((answer) => answer.item))],
      hasRefused: refused.length > 0,
      refusedItems: [
        ...new Set(
          refused
            .map((answer) => answer.item)
            .filter((refusedItem) => this.#isOpen(refusedItem)),
        ),
      ],
    } satisfies Partial<Snapshot>;
  }

  /** The items with an answer that the kernel has not acknowledged. */
  get unconfirmedItems(): readonly ItemKey[] {
    const unconfirmed = this.answers.filter(
      ({ state, versions }) =>
        state === "refused" || responsesOf(versions).length > 0,
    );
    return [...new Set(unconfirmed.map(({ item }) => item))];
  }

  /** The versions held whose response is a file. */
  get files(): readonly Version[] {
    return this.answers
      .flatMap(({ versions }) => versions)
      .filter(({ save }) => fileMember(save.value, "data") !== undefined);
  }

  /** Whether a version of `response` to `item` is not settled. */
  holds(item: ItemKey, response: ResponseId): boolean {
    return this.#answerTo(item, response)?.versions[0] !== undefined;
  }

  /**
   * The saves of the answer of `save` that the pages of the device hold, or
   * held as the queue before this one closed, but for those given after it.
   */
  async heldUntil({ item, response, order }: HeldSave): Promise<HeldSave[]> {
    const listed = await this.#wait.answer(this.#store.list(this.#attempt));
    const own = this.answers
      .flatMap(({ versions }) => versions)
      .flatMap(({ save, beside = [] }) => [...beside, save]);
    return [...own, ...(listed?.saves ?? [])].filter(
      (held) =>
        held.item === item && held.response === response && held.order <= order,
    );
  }

  /**
   * Takes `given` as a version of its answer, and writes it to the store,
   * unless `isKept` is false; it is held once that succeeds.
   */
  give(
    given: Omit<HeldSave, "id" | "attempt" | "order">,
    isKept: boolean,
  ): Answer {
    const { versions } = this.#answerOf(given);
    const before = versions.at(-1)?.save;
    const save = {
      ...given,
      // A state given alone takes the place of the version before it, whose
      // response it carries until the kernel holds that.
      value: given.value ?? before?.value,
      // The candidate goes on from the response before it, if any, not from
      // what the kernel has recorded since.
      replaces: (responsesOf(versions).at(-1)?.save ?? given).replaces,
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
      this.#write(answer, version);
    }
    return answer;
  }

  /**
   * Takes up the versions of `previous`, the queue of a controller of the
   * attempt closed since, that its store has not taken: no other holds them.
   */
  takeOver(previous: SaveQueue): void {
    for (const { versions } of previous.answers) {
      const beside = versions.flatMap((version) => [
        ...(version.beside ?? []),
        version.save,
      ]);
      for (const { save, writing, isUnstored } of versions) {
        if (writing !== undefined && isUnstored !== false) {
          const version: Version = { save, isFromEarlierPage: true, beside };
          this.#write(this.#add(version, "accepted"), version);
        }
      }
    }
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

  /** Notes that no item but those of `open` takes an answer any more. */
  keepOpen(open: readonly ItemKey[]): void {
    this.#open = open;
    this.#giveUpClosed();
  }

  /**
   * Removes `version` of `answer`, which the kernel has taken, with those given
   * before it, which would take its place. Those given after it take the place
   * of `recorded`, unless that is unknown.
   */
  async settle(
    answer: Answer,
    { save }: Version,
    recorded: QtiValue | undefined,
  ): Promise<void> {
    const { item, response, order } = save;
    const following = (held: HeldSave) =>
      recorded !== undefined &&
      held.item === item &&
      held.response === response &&
      held.order > order
        ? { ...held, replaces: recorded }
        : held;
    this.#mark(answer, save, "saved");
    await this.#remove(answer, goingWith(save, true), following);
  }

  /**
   * Removes `version` of `answer`, which the kernel refused, and, where its
   * item `isClosed`, those given before it, as an item that takes no answer
   * takes none of them either.
   */
  async refuse(
    answer: Answer,
    { save }: Version,
    isClosed: boolean,
  ): Promise<void> {
    if (isClosed) {
      this.#closed.add(answer.item);
    }
    this.#mark(answer, save, "refused");
    await this.#remove(answer, goingWith(save, isClosed));
  }

  /**
   * Removes `answer`, for which the kernel keeps one given elsewhere: it is
   * then as though the candidate had not given it here.
   */
  async drop(answer: Answer): Promise<void> {
    const ids = new Set(answer.versions.map(({ save }) => save.id));
    this.answers.splice(this.answers.indexOf(answer), 1);
    await this.#remove(answer, ({ id }) => ids.has(id));
  }

  /**
   * Removes what the store holds for the attempt, once it is completed. The
   * newest response of each answer, if any is not settled, leaves its
   * identifier, by which the attempt opened again learns whether the kernel
   * took it.
   */
  async clear(): Promise<void> {
    await this.#isDone(this.#store.clear(this.#attempt));
    for (const { versions } of [...this.answers]) {
      const last = responsesOf(versions).at(-1);
      if (last !== undefined) {
        await this.#isDone(this.#store.put(emptied(last.save)));
      }
    }
  }

  /** Takes up the saves listed, but for those removed since they were read. */
  #takeUp({ saves, unreadable }: HeldSaves): void {
    // The store lists them in any order.
    for (const save of saves.toSorted(
      (one, other) => one.order - other.order,
    )) {
      if (!this.#removed?.some((isOver) => isOver(save))) {
        this.#add({ save, isFromEarlierPage: true }, "held");
      }
    }
    this.#removed = undefined;
    if (unreadable > 0) {
      this.#onChange({ failure: new UnreadableSavesError(unreadable) });
    }
  }

  /** Whether `item` may still take an answer. */
  #isOpen(item: ItemKey): boolean {
    return !this.#closed.has(item) && this.#open?.includes(item) !== false;
  }

  /**
   * Removes, as refused, the versions no longer sent to an item that takes no
   * answer any more: held, they would keep the attempt from ending.
   */
  #giveUpClosed(): void {
    for (const answer of this.answers) {
      for (const version of answer.versions) {
        if (version.isUnsent && !this.#isOpen(answer.item)) {
          void this.refuse(answer, version, false);
        }
      }
    }
  }

  /**
   * Removes the versions of `answer` that `isOver` tells, and what the store
   * holds of them, and has the others give way to what `following` makes of
   * them.
   */
  async #remove(
    answer: Answer,
    isOver: (save: HeldSave) => boolean,
    following = (save: HeldSave) => save,
  ): Promise<void> {
    // Before the store, so that clear() writes nothing of one settled there.
    answer.versions = answer.versions.filter(({ save }) => !isOver(save));
    for (const version of answer.versions) {
      version.save = following(version.save);
    }
    this.#removed?.push(isOver);
    await this.#isDone(
      this.#store.update(this.#attempt, (save) =>
        isOver(save) ? undefined : following(save),
      ),
    );
  }

  /** Writes `version` of `answer` to the store; it is held once that succeeds. */
  #write(answer: Answer, version: Version): void {
    const writing = this.#isDone(this.#store.put(version.save));
    version.writing = writing;
    const slow = setTimeout(() => {
      version.isUnstored = true;
      this.#onChange();
    }, WRITING_MILLISECONDS);
    void writing.then((isStored) => {
      clearTimeout(slow);
      version.isUnstored = !isStored;
      if (isStored) {
        this.#mark(answer, version.save, "held");
      }
      this.#onChange();
    });
  }

  #answerTo(item: ItemKey, response: ResponseId): Answer | undefined {
    return this.answers.find(
      (answer) => answer.item === item && answer.response === response,
    );
  }

  #answerOf({ item, response }: Pick<HeldSave, "item" | "response">): Answer {
    let answer = this.#answerTo(item, response);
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
    const { order } = version.save;
    answer.order = Math.max(answer.order, order);
    if (!isStateAlone(version.save)) {
      answer.responseOrder = Math.max(answer.responseOrder ?? order, order);
    }
    this.#mark(answer, version.save, state);
    return answer;
  }

  /** Notes how far `save` has come, if it holds the last response given. */
  #mark(answer: Answer, { order }: HeldSave, state: SaveState): void {
    if (order === answer.responseOrder) {
      answer.state = state;
    }
  }

  /** Whether the store has done `request` in time. */
  async #isDone(request: Promise<void>): Promise<boolean> {
    return (await this.#wait.answer(request.then(() => true))) ?? false;
  }
}
