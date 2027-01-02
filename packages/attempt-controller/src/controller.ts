import {
  type AttemptStatus,
  CandidateClient,
  type Connection,
  type FileId,
  type ItemKey,
  type ItemView,
  MAX_WAIT_SECONDS,
  pauseBeforeRetry,
  type ProblemCode,
  ProblemError,
  type QtiValue,
  type ResponseId,
  type SavedResponses,
  type SaveId,
  secondsOnWay,
  UnexpectedResponseError,
} from "@provatia/kernel-client";

import { Countdown } from "./countdown.js";
import {
  asError,
  ControllerClosedError,
  ItemNotOnScreenError,
  UnsentResponseError,
} from "./errors.js";
import { fileMember, givenFile, withFileData } from "./file-response.js";
import type { Highlighting } from "./highlight-holding.js";
import type { Highlight } from "./highlights.js";
import {
  brokenConstraints,
  NO_ITEM,
  playsOf,
  presented,
} from "./item-on-screen.js";
import {
  isLastingRefusal,
  isRefusal,
  isRefusedChange,
  isRefusedRetrieval,
  MAX_TIMER_MILLISECONDS,
  pause,
  refusalCode,
  RepeatedRequests,
} from "./repeated-requests.js";
import { isSame } from "./same-response.js";
import {
  type Answer,
  emptied,
  isLate,
  newest,
  responsesOf,
  saveIdentifier,
  SaveQueue,
  type Version,
} from "./save-queue.js";
import { deviceStore, type SaveStore } from "./save-store.js";
import type { Breaks, Snapshot } from "./snapshot.js";

/**
 * The minutes before the end of a time limit at which the candidate is
 * warned, until the kernel states its delivery's, as it does unless told
 * otherwise (`specs/kernel/deliveries` "Time warning minutes").
 */
const DEFAULT_WARNING_MINUTES = 5;

/**
 * How long an item that is due waits for the answer to a move, which may bring
 * it: the kernel sends both at the same moment, and the item takes longer over
 * a slow network.
 */
const MOVE_WAIT_MILLISECONDS = 3000;

/**
 * How long a waiting request waits while the candidate has no item to work on,
 * and so sends nothing else that would find out that it is lost.
 */
const IDLE_WAIT_SECONDS = 20;

/**
 * A move the candidate asks for.
 */
export type Move =
  | { readonly move: "next" }
  | { readonly move: "previous" }
  | { readonly move: "item"; readonly item: ItemKey }
  | { readonly move: "end_test_part" };

/**
 * The refusals of what the candidate asks for that something else has
 * overtaken: the attempt stands at another item, at its end, or before a stage
 * or a test part that it awaits, or the item has changed, or has closed.
 */
const OVERTAKEN: ReadonlySet<ProblemCode | undefined> = new Set([
  "attempt_not_in_progress",
  "awaiting_opening",
  "awaiting_stage",
  "item_not_open",
  "stale_position",
  "stale_revision",
]);

/** What the kernel has told of an item. */
interface Recorded {
  /** The version of the attempt as it last told of the item. */
  readonly version: number;
  /** The latest revision known of its session. */
  readonly revision: number;
  /** The responses it had recorded, as it last told them. */
  readonly responses: Snapshot["responses"];
  /** Whether the item has changed since it told them. */
  readonly isOutdated?: boolean;
}

/**
 * A function told of every new snapshot.
 */
export type SnapshotListener = (snapshot: Snapshot) => void;

/**
 * How the controller holds what it has not saved, and how long it runs.
 */
export interface OpenOptions {
  /**
   * Where responses are held on the device until the kernel acknowledges
   * them; IndexedDB when the runtime has it. A runtime without IndexedDB
   * must name one.
   */
  readonly store?: SaveStore;
  /**
   * Closes the controller once it is aborted, as {@link
   * AttemptController.close} does, also while the attempt is being opened,
   * which then rejects with a {@link ControllerClosedError}.
   */
  readonly signal?: AbortSignal;
  /**
   * The controller, closed since, that had an attempt open in this page. If it
   * is the same attempt, as with a new candidate session token, the responses
   * that the device did not take from it are taken up with those it holds.
   */
  // eslint-disable-next-line @typescript-eslint/no-use-before-define -- a controller may be opened after another
  readonly previous?: AttemptController | undefined;
}

/**
 * An attempt, run through the candidate endpoints of the kernel with no
 * interface and no DOM, and exposed as a {@link Snapshot}.
 *
 * The candidate's operations reach the kernel one after another, in the
 * order they are given, a response as it was given last. It shows at once and
 * is sent until the kernel acknowledges or refuses it, through a closed page
 * if need be, as {@link SaveQueue} holds it; a play and a comment are sent in
 * the same way and not held on the device, and so are a move, a submission,
 * and the end.
 *
 * The kernel decides where the attempt stands. Its state, position, and
 * timers arrive with every answer, and with those of the waiting request
 * that is open as long as the attempt is; the latest version wins:
 *
 * ```mermaid
 * stateDiagram-v2
 *   [*] --> Item: #present
 *   [*] --> Suspended: #adopt
 *   Item --> Item: #present
 *   Item --> Suspended: #adopt, without the item for a break
 *   Suspended --> Item: #adopt
 *   [*] --> Awaiting: #await
 *   Item --> Awaiting: #await
 *   Awaiting --> Item: #present
 *   Item --> Completed: #complete
 *   Suspended --> Completed: #complete
 *   Awaiting --> Completed: #complete
 * ```
 *
 * @example
 * ```ts
 * import {
 *   AttemptController,
 *   memoryStore,
 * } from "@provatia/attempt-controller";
 *
 * // An attempt on a device without storage, closed once it is completed.
 * const controller = await AttemptController.open(
 *   {
 *     baseUrl: "https://kernel.example",
 *     candidateSessionToken: "ten_06hzp1s2bq4m9c7xk3d5r8tvwa_<64 hexadecimal digits>",
 *   },
 *   { store: memoryStore() },
 * );
 * controller.subscribe((snapshot) => {
 *   if (snapshot.state === "completed") {
 *     controller.close();
 *   }
 * });
 * ```
 */
export class AttemptController {
  readonly #client: CandidateClient;
  readonly #saves: SaveQueue;
  readonly #listeners = new Set<SnapshotListener>();
  /** Aborted by {@link AttemptController.close}. */
  readonly #closing = new AbortController();
  readonly #countdown = new Countdown(() => this.#update());
  readonly #requests = new RepeatedRequests(
    this.#closing.signal,
    (outcome) => {
      this.#update({
        isConnected: outcome !== "unanswered",
        isUnavailable: outcome === "unavailable",
        isTenantSuspended: outcome === "tenant_suspended",
      });
    },
    this.#countdown,
  );
  /** What the kernel has recorded of each item it has told of. */
  readonly #recorded = new Map<ItemKey, Recorded>();
  /** The files asked for, but for those refused. */
  readonly #files = new Map<FileId, Promise<Blob>>();
  #snapshot: Snapshot;
  /** The latest version of the attempt's state adopted. */
  #version = -1;
  /** The operations given so far, which run one after another. */
  #operations: Promise<void> = Promise.resolve();
  /** The last move or submission, until it is answered. */
  #moving: Promise<void> | undefined;
  /** The answer being sent, in which version, and what ends that. */
  #delivery:
    | {
        readonly answer: Answer;
        version: Version;
        readonly ending: AbortController;
      }
    | undefined;
  /**
   * Whether the kernel last told of a suspension, a client's or a break. The
   * snapshot may show it for longer: until the item is retrieved.
   */
  #isSuspended = false;
  /**
   * Whether the kernel takes no change until the suspension ends: in a break,
   * and in a client's suspension once it has refused one. For 90 seconds after
   * a client suspended the attempt it takes what was given before
   * (`specs/kernel/attempts` "Changes given before a suspension"), and by its
   * clock alone, so that it is asked.
   */
  #takesNoChange = false;
  /** The version at which it last refused a change for a suspension. */
  #refusedAt: number | undefined;
  /**
   * The version as of which the item at the candidate's position has yet to be
   * shown, if it has.
   */
  #due: number | undefined;
  /** Aborted, and replaced, as a newer state raises what is due. */
  #raising = new AbortController();
  /** The retrieval of the item that is due, while it is under way. */
  #retrieval: Promise<void> | undefined;
  /** The timer of the next retrieval of the item on screen. */
  #renewal: ReturnType<typeof setTimeout> | undefined;
  /** The operations on the highlights, once asked for. */
  #highlighting: Promise<Highlighting> | undefined;
  /**
   * The candidate's highlights and notes, which the snapshot shows while an
   * item is on screen.
   */
  #highlights: readonly Highlight[] = [];
  /**
   * The break the candidate asks for, by the save identifier of its request,
   * until it starts or they take it back.
   */
  #breakAskedFor: SaveId | undefined;
  /**
   * The breaks asked for that nobody waits for any more: the kernel may have
   * started one all the same, or do so once its request arrives.
   */
  readonly #breaksTakenBack = new Set<SaveId>();

  private constructor(client: CandidateClient, store: SaveStore) {
    this.#client = client;
    this.#saves = new SaveQueue(client.attempt, store, (change) => {
      this.#update(change);
    });
    this.#snapshot = {
      ...NO_ITEM,
      ...this.#saves.shown(undefined),
      attempt: client.attempt,
      pnpDocument: client.pnpDocument,
      supports: client.supports,
      state: "in_progress",
      positionChange: "started",
      isAwaitingStage: false,
      isConnected: true,
      isUnavailable: false,
      isTenantSuspended: false,
      timers: [],
      untilDeliveryEnd: undefined,
      deliveryEndComesFirst: false,
      untilOpening: undefined,
      breaks: undefined,
      timeWarningMinutes: DEFAULT_WARNING_MINUTES,
      refusals: [],
      review: undefined,
      highlights: [],
      failure: undefined,
    };
  }

  /**
   * Opens the attempt a candidate session token is for. The snapshot shows
   * the item at the candidate's position, with the responses the kernel
   * recorded and those still held on the device over them, which are sent
   * again: of a completed attempt too, whose review shows once it arrives,
   * so that the kernel's refusals tell which it did not take. A store that
   * cannot list its saves, or cannot read some, is the snapshot's `failure`.
   *
   * A request that gets no answer is sent again until it does, so that an
   * attempt asked for without a connection opens once there is one. Rejects
   * with the kernel's refusal.
   */
  static async open(
    connection: Connection,
    {
      store = deviceStore(),
      signal = new AbortController().signal,
      previous,
    }: OpenOptions = {},
  ): Promise<AttemptController> {
    // What is no URL throws here, as no repeat mends it.
    const baseUrl = new URL(connection.baseUrl);
    const client = await new RepeatedRequests(signal, () => undefined).send(
      () => CandidateClient.connect({ ...connection, baseUrl }, { signal }),
      isRefusal,
    );
    const controller = new AttemptController(client, store);
    signal.addEventListener("abort", () => controller.close(), { once: true });
    let isBegun = false;
    await controller.#saves.load(() => {
      if (isBegun) {
        controller.#send(...controller.#saves.answers);
        controller.#update();
      }
    });
    if (previous?.snapshot.attempt === client.attempt) {
      controller.#saves.takeOver(previous.#saves);
    }
    await controller.#requests.send(
      (signal) => controller.#showPosition(signal),
      isRefusedRetrieval,
    );
    isBegun = true;
    controller.#send(...controller.#saves.answers);
    // #follow reports its failure in the snapshot.
    void controller.#follow();
    return controller;
  }

  /** The attempt as it stands. */
  get snapshot(): Snapshot {
    return this.#snapshot;
  }

  /**
   * The seconds left now until the first time limit that holds the item on
   * screen ends, or the delivery does, `Infinity` where neither has an end: a
   * snapshot has the times as they stood when it was made.
   */
  get secondsLeft(): number {
    return this.#countdown.secondsLeft;
  }

  /**
   * Tells `listener` of every snapshot from now on, until the returned
   * function is called.
   */
  subscribe(listener: SnapshotListener): () => void {
    this.#listeners.add(listener);
    return () => {
      this.#listeners.delete(listener);
    };
  }

  /**
   * Records `value` as the response `response` to `item`, with the `state` a
   * portable custom interaction reports with it; or that state alone, where
   * `value` is undefined, while the response stays as it is. The snapshot shows
   * it at once as `accepted`, as `held` once it is stored on the device, and as
   * `saved` once the kernel acknowledges it. A value that holds a file, as
   * `fileValue` gives one, is uploaded, and then names the candidate file by
   * its `id`. A response given again before it is saved is sent as it was given
   * last, and as before only where the kernel refuses that.
   *
   * A response to an item shown before, as text typed until the next item
   * arrived, is sent like any other, and the kernel decides whether that item
   * still takes it; a refusal is one of the snapshot's `refusals`. One given
   * during a break is held, and saved once the attempt goes on, and so is one
   * given while a client has the attempt suspended, unless the kernel takes it
   * as one given before.
   *
   * Throws an {@link ItemNotOnScreenError} for an item that has not been
   * shown, holding and sending nothing.
   */
  respond(
    item: ItemKey,
    response: ResponseId,
    value: QtiValue | undefined,
    state?: string,
  ): void {
    const { item: view, responses, states, brokenConstraints } = this.#snapshot;
    this.#requireShown(item);
    // The device keeps nothing of an attempt that has ended, whose refusal of
    // the response follows at once.
    const replaces = this.#recorded.get(item)?.responses[response];
    const answer = this.#saves.give(
      { item, response, value, state, replaces },
      this.#snapshot.state !== "completed",
    );
    if (this.#upload === answer) {
      this.#delivery?.ending.abort();
    }
    this.#update(
      view?.item === item
        ? {
            states:
              state === undefined ? states : { ...states, [response]: state },
            ...(value !== undefined && {
              responses: { ...responses, [response]: value },
              brokenConstraints: Object.fromEntries(
                Object.entries(brokenConstraints).filter(
                  ([name]) => name !== response,
                ),
              ),
            }),
          }
        : {},
    );
    this.#send(answer);
  }

  /**
   * Counts a play of the media interaction bound to `response` of `item`,
   * sent again until the kernel answers. The snapshot shows it counted at
   * once, and the count before it again if the kernel refuses the play, as one
   * beyond `max-plays`, for which the result rejects. Rejects too, with an
   * {@link ItemNotOnScreenError}, for an item that is not on screen, though it
   * was shown before.
   */
  async play(item: ItemKey, response: ResponseId): Promise<void> {
    this.#requireOnScreen(item);
    const save = saveIdentifier();
    const before = this.#snapshot.responses[response];
    const played: QtiValue = { base: { integer: playsOf(before) + 1 } };
    this.#showResponse(item, response, played);
    await this.#repeat(async () => {
      try {
        const counted = await this.#change(item, (signal) =>
          this.#client.play(
            item,
            { response, save, revision: this.#revisionOf(item) },
            { signal },
          ),
        );
        this.#showResponse(item, response, counted.responses[response]);
      } catch (error) {
        if (
          error instanceof ProblemError &&
          this.#snapshot.responses[response] === played
        ) {
          this.#showResponse(item, response, before ?? { base: null });
        }
        throw error;
      }
    });
  }

  /**
   * Saves `comment` as the candidate's comment on `item`, in place of any
   * before. The snapshot shows it once the kernel acknowledges it. One on an
   * item shown before, or given during a break or a suspension, is sent as
   * {@link AttemptController.respond} sends a response. Rejects with the
   * refusal of the kernel or of an intermediary, and where `respond` throws.
   */
  async comment(item: ItemKey, comment: string): Promise<void> {
    this.#requireShown(item);
    const save = saveIdentifier();
    await this.#enqueue(async () => {
      const saved = await this.#change(item, (signal) =>
        this.#client.comment(
          item,
          { save, revision: this.#revisionOf(item), comment },
          { signal },
        ),
      );
      if (this.#snapshot.item?.item === item) {
        this.#update({ comment: saved.comment });
      }
    });
  }

  /**
   * The bytes of `file`, which a response of the attempt names by its `id`,
   * during the attempt and in its review. The kernel is asked for them until
   * it answers, and once however often this is called. Rejects with the
   * refusal of the kernel or of an intermediary, after which a further call
   * asks again.
   */
  file(file: FileId): Promise<Blob> {
    let bytes = this.#files.get(file);
    if (bytes === undefined) {
      bytes = this.#requests.send(
        (signal) => this.#client.file(file, { signal }),
        isRefusedChange,
        this.#closing.signal,
      );
      this.#files.set(file, bytes);
      bytes.catch(() => this.#files.delete(file));
    }
    return bytes;
  }

  /**
   * The operations on the candidate's highlights and notes, once their
   * code has loaded, which it does at the first call, and at the next one
   * where it did not; the snapshot shows those the device holds soon after.
   * They send nothing.
   */
  highlights(): Promise<Highlighting> {
    this.#highlighting ??= import("./highlight-holding.js").then(
      ({ Highlighting }) =>
        new Highlighting({
          attempt: this.#client.attempt,
          shown: () => this.#highlights,
          show: (highlights) => {
            this.#highlights = highlights;
            this.#update();
          },
          fail: (error) => this.#fail(error),
          isCompleted: () => this.#snapshot.state === "completed",
        }),
      (error: unknown) => {
        this.#highlighting = undefined;
        throw error;
      },
    );
    return this.#highlighting;
  }

  /**
   * Moves the candidate from the item on screen as it is called, once the
   * responses given before are saved. A move the kernel refuses as it would
   * the submission it makes, which `moves.next_submits` of the item view
   * announces, rejects, and the snapshot holds the constraints the responses
   * break. Where the attempt has gone on from that item meanwhile, as at the
   * end of its time or by another connection, the snapshot shows where it
   * stands, and no other item is passed over. Rejects with an
   * {@link UnsentResponseError} while a response to the item is held and no
   * longer sent, and where a client has suspended the attempt first, unless the
   * move ends the test: it is then made as the attempt goes on.
   *
   * A move that gets no answer is sent again under its first identifier, so
   * that one whose answer was lost moves the candidate once; a response given
   * meanwhile is sent before it.
   */
  navigate(move: Move): Promise<void> {
    const view = this.#snapshot.item;
    const from = view?.item;
    const isRefused =
      move.move === "next" && view?.moves.next_ends_test === true
        ? isLastingRefusal
        : isRefusal;
    const save = saveIdentifier();
    let isRepeated = false;
    return this.#bring(async (signal) => {
      if (from === undefined) {
        throw new ItemNotOnScreenError();
      }
      if (this.#snapshot.item?.item === from) {
        this.#requireSent(from);
      } else if (!isRepeated) {
        return;
      }
      try {
        const outcome = await this.#client.move(
          { save, from, ...move },
          { signal },
        );
        if ("item" in outcome) {
          this.#present(outcome);
        } else {
          await this.#adopt(outcome);
        }
      } catch (error) {
        this.#showBrokenConstraints(error);
        if (!OVERTAKEN.has(refusalCode(error))) {
          isRepeated ||= !isRefused(error);
          throw error;
        }
        await this.#showPosition(signal);
      }
    }, isRefused);
  }

  /**
   * Submits the item on screen, once the responses given before are saved:
   * through the end-attempt interaction bound to `interaction`, where one is
   * given, whose response the submission sets to true. Rejects as
   * {@link AttemptController.navigate} does, and where something else has
   * changed the item since, as another page: the snapshot then shows the item
   * as it stands. Rejects with the refusal `attempt_suspended`, the item not
   * submitted, where a client suspended the attempt first; where one did
   * before the snapshot shows what the submission brought, it waits until the
   * attempt goes on.
   *
   * Resolves with whether the item was submitted with the responses that
   * stand, and not with those before a response given meanwhile.
   */
  async submit(interaction?: ResponseId): Promise<boolean> {
    const item = this.#snapshot.item?.item;
    const save = saveIdentifier();
    const stated: number[] = [];
    let isUpToDate = false;
    await this.#bring(async (signal) => {
      this.#requireSent(item);
      const revision = this.#revisionOf(item);
      stated.push(revision);
      try {
        const submitted = await this.#client.submit(
          item,
          {
            save,
            revision,
            ...(interaction === undefined ? {} : { interaction }),
          },
          { signal },
        );
        // The submission advances the revision by one. The item is further on
        // where a request before this one, whose answer was lost, submitted
        // it, and a response was saved since.
        isUpToDate = stated.includes(submitted.revision - 1);
      } catch (error) {
        this.#showBrokenConstraints(error);
        if (OVERTAKEN.has(refusalCode(error))) {
          await this.#showPosition(signal);
        }
        throw error;
      }
      this.#update({ brokenConstraints: {} });
      await this.#showPosition(signal);
      // One given since the request was sent waits for this operation to end.
      isUpToDate &&= !this.#saves.answers.some(
        (answer) => answer.item === item && newest(answer) !== undefined,
      );
    });
    if (this.#isSuspended) {
      // The kernel gives what the submission brought once the attempt goes on.
      await this.#retrieve(this.#version);
    }
    return isUpToDate;
  }

  /**
   * Ends the attempt, once the operations given before are applied, and, where
   * a client has suspended it first, as it goes on. Rejects with an
   * {@link UnsentResponseError} while a response to any item is held and no
   * longer sent.
   */
  end(): Promise<void> {
    return this.#repeat(async (signal) => {
      if (this.#snapshot.unsentItems.length > 0) {
        throw new UnsentResponseError();
      }
      try {
        await this.#adopt(await this.#client.end({ signal }));
      } catch (error) {
        // Ended before, as by a request whose answer was lost.
        if (!OVERTAKEN.has(refusalCode(error))) {
          throw error;
        }
        await this.#showPosition(signal);
      }
    }, isLastingRefusal);
  }

  /**
   * Asks the kernel for a break, once the responses given before are saved.
   * The snapshot's `breaks` says that it is asked for, the time running, until
   * the kernel starts it, and that takes as long as no request is answered.
   * Does nothing while one is asked for or running. Rejects with the kernel's
   * refusal, as once the time of breaks is used up.
   */
  async takeBreak(): Promise<void> {
    if (
      this.#snapshot.breaks?.state === "asked_for" ||
      this.#snapshot.breaks?.state === "running"
    ) {
      return;
    }
    const save = saveIdentifier();
    this.#breakAskedFor = save;
    this.#update();
    try {
      await this.#repeat(async (signal) => {
        if (this.#breakAskedFor === save) {
          await this.#adopt(await this.#client.takeBreak({ save }, { signal }));
        }
      });
    } finally {
      if (this.#breakAskedFor === save) {
        this.#breakAskedFor = undefined;
        this.#update();
      }
    }
  }

  /**
   * Takes back the request for a break that has not started. One that the
   * kernel has started, though its answer has not arrived, ends as soon as the
   * attempt controller learns of it, and the snapshot shows the item
   * throughout.
   */
  takeBreakBack(): void {
    this.#forgetBreak();
    this.#update();
  }

  /**
   * Returns from the break the candidate is on, after which the snapshot
   * shows the item again; does nothing where they are on none. Where a client
   * has suspended the attempt meanwhile, or it has ended, the snapshot shows
   * that instead.
   */
  async returnFromBreak(): Promise<void> {
    const current = this.#snapshot.status?.breaks?.current;
    if (current !== undefined) {
      await this.#endBreak(current);
    }
  }

  /**
   * Sends again at once what waits for its pause, or, but for a file, for its
   * answer, and asks where the attempt stands. A host calls it when the device
   * says that it is online, or shows its page again: the clock the times are
   * counted by may have stood still while the device slept.
   */
  reconnect(): void {
    this.#requests.resume();
  }

  /**
   * Stops following the attempt: the requests on their way are aborted, and
   * the pending operations reject with a {@link ControllerClosedError}. What
   * the kernel has not acknowledged stays held on the device.
   */
  close(): void {
    this.#closing.abort();
    this.#delivery?.ending.abort();
    clearTimeout(this.#renewal);
    this.#countdown.stop();
  }

  /**
   * Has the device forget the attempt, as once the attempt controller learns
   * that it is completed. A host calls it that knows so from elsewhere, where
   * the kernel refuses the candidate session token and does not say why.
   * Resolves with the items whose last response the kernel has not
   * acknowledged.
   */
  async leaveEnded(): Promise<readonly ItemKey[]> {
    const items = this.#saves.unconfirmedItems;
    await this.#forgetHeld();
    return items;
  }

  /** Has nobody wait any more for the break asked for, if any. */
  #forgetBreak(): void {
    if (this.#breakAskedFor !== undefined) {
      this.#breaksTakenBack.add(this.#breakAskedFor);
      this.#breakAskedFor = undefined;
    }
  }

  /**
   * Has the kernel end the break `current`. Not after the operations given
   * before: a save refused for the break waits among them for its end.
   */
  async #endBreak(current: SaveId): Promise<void> {
    await this.#requests.send(async (signal) => {
      let status: AttemptStatus;
      try {
        status = await this.#client.returnFromBreak(
          { break: current },
          { signal },
        );
      } catch (error) {
        if (!(error instanceof ProblemError) || error.status !== 409) {
          throw error;
        }
        status = await this.#client.state(undefined, { signal });
      }
      await this.#adopt(status);
    }, isRefusedRetrieval);
  }

  #isClosed(): boolean {
    return this.#closing.signal.aborted;
  }

  /** Requires `item` to be the one on screen. */
  #requireOnScreen(item: ItemKey): void {
    if (this.#snapshot.item?.item !== item) {
      throw new ItemNotOnScreenError();
    }
  }

  /** Requires `item` to be one that has been shown. */
  #requireShown(item: ItemKey): void {
    // The kernel has told of each item shown.
    if (!this.#recorded.has(item)) {
      this.#requireOnScreen(item);
    }
  }

  /**
   * Requires `item`, the one on screen as it was asked to be left, to be one
   * whose responses leaving it would not leave unsent.
   */
  #requireSent(item: ItemKey | undefined): asserts item is ItemKey {
    if (item === undefined) {
      throw new ItemNotOnScreenError();
    }
    if (this.#snapshot.unsentItems.includes(item)) {
      throw new UnsentResponseError();
    }
  }

  /**
   * Runs `operation`, given the signal to send its requests with, after the
   * operations given before it.
   */
  #enqueue(operation: (signal: AbortSignal) => Promise<void>): Promise<void> {
    const result = this.#operations.then(async () => {
      if (this.#isClosed()) {
        throw new ControllerClosedError();
      }
      try {
        await operation(this.#requests.resuming);
      } catch (error) {
        throw this.#isClosed() ? new ControllerClosedError() : error;
      }
    });
    // The failure reaches whoever asked through `result`; the next operation
    // runs whatever it was.
    this.#operations = result.catch(() => undefined);
    return result;
  }

  /**
   * Runs `operation` as {@link AttemptController.#enqueue} does, and again
   * while it gets no answer. Each run waits its turn among the operations,
   * and the pauses between them do not, so that a response given meanwhile
   * is sent. A failure that `isRefused` holds of is the last.
   */
  #repeat(
    operation: (signal: AbortSignal) => Promise<void>,
    isRefused: (error: unknown) => boolean = isRefusal,
  ): Promise<void> {
    return this.#requests.send(() => this.#enqueue(operation), isRefused);
  }

  /** Runs `operation`, which brings an item, as {@link #repeat} does. */
  #bring(
    operation: (signal: AbortSignal) => Promise<void>,
    isRefused?: (error: unknown) => boolean,
  ): Promise<void> {
    const bringing = this.#repeat(operation, isRefused);
    const moving = bringing
      .catch(() => undefined)
      .finally(() => {
        if (this.#moving === moving) {
          this.#moving = undefined;
        }
      });
    this.#moving = moving;
    return bringing;
  }

  /**
   * Has each of `answers` settled in its turn: by its newest version, and by
   * an older one only where the kernel, or an intermediary in its place, takes
   * none after it.
   */
  #send(...answers: readonly Answer[]): void {
    for (const answer of answers) {
      this.#enqueue(async () => {
        for (
          let version = newest(answer);
          version !== undefined;
          version = newest(answer)
        ) {
          await this.#deliver(answer, version);
        }
      }).catch((error: unknown) => {
        this.#fail(error);
      });
    }
  }

  /**
   * Sends `version` of `answer`, or what the candidate gives in its place
   * before a request gets an answer, until the kernel acknowledges or refuses
   * it: a file it holds as an upload, and any other response in a save. One
   * that gives way to a response given elsewhere since is not sent. Where
   * another page has given a later response since the kernel applied it, the
   * acknowledgement carries that one, and the snapshot shows it. A file is
   * given up once its response is given again or its item takes no answer, as
   * what comes after it would wait for minutes; of the latter, a save of
   * nothing under its identifier learns whether the kernel took it.
   */
  async #deliver(answer: Answer, version: Version): Promise<void> {
    const { item, response } = answer;
    const delivery = { answer, version, ending: new AbortController() };
    this.#delivery = delivery;
    let stated = 0;
    let saved: SavedResponses | undefined;
    try {
      saved = await this.#change(
        item,
        async (signal) => {
          const revision = await this.#basis(answer);
          if (revision === undefined) {
            return undefined;
          }
          stated = revision;
          delivery.version = newest(answer) ?? version;
          const { save, writing } = delivery.version;
          const { id, value, state } = save;
          await writing;
          const file = value && givenFile(value);
          return file === undefined
            ? this.#client.save(
                item,
                {
                  save: id,
                  revision,
                  responses: value === undefined ? {} : { [response]: value },
                  ...(state === undefined
                    ? {}
                    : { states: { [response]: state } }),
                },
                // Not the signal of the delivery, which spares a file from
                // being sent anew as the connection returns.
                { signal: this.#requests.resuming },
              )
            : this.#client.upload(
                item,
                {
                  response,
                  save: id,
                  revision,
                  ...(file.name === undefined ? {} : { name: file.name }),
                  ...(state === undefined ? {} : { state }),
                },
                file.file,
                { signal },
              );
        },
        delivery.ending.signal,
      ).finally(() => {
        this.#delivery = undefined;
      });
    } catch (error) {
      const sent = delivery.version;
      if (delivery.ending.signal.aborted && !this.#isClosed()) {
        return;
      }
      if (error instanceof UnexpectedResponseError) {
        this.#saves.stopSending(sent);
        this.#fail(error);
        return;
      }
      if (!(error instanceof ProblemError)) {
        throw error;
      }
      if (error.status === 401) {
        // A new candidate session token may save the response yet, unless the
        // attempt is completed.
        if (this.#snapshot.state === "completed") {
          await this.#saves.refuse(answer, sent, true);
        }
        throw error;
      }
      const { problem } = error;
      if (problem.code === "item_not_open") {
        this.#giveUpFiles((held) => held === item);
      }
      await this.#saves.refuse(answer, sent, OVERTAKEN.has(problem.code));
      const { refusals, brokenConstraints: broken } = this.#snapshot;
      const { value, order } = sent.save;
      this.#update(
        order === answer.responseOrder
          ? {
              refusals: [...refusals, { item, response, value, problem }],
              brokenConstraints:
                this.#snapshot.item?.item === item
                  ? { ...broken, ...brokenConstraints(problem) }
                  : broken,
            }
          : {},
      );
      if (problem.code === "attempt_not_in_progress") {
        this.reconnect();
      }
      return;
    }
    if (saved === undefined) {
      await this.#giveWay(answer);
      return;
    }
    const { save, isFromEarlierPage } = delivery.version;
    const recorded = saved.responses[response];
    const data = fileMember(save.value, "data");
    // Nothing has changed the item since `save`.
    const isLast = saved.revision === stated + 1;
    await this.#saves.settle(
      answer,
      delivery.version,
      isLast || isSame(save.value, recorded) ? recorded : undefined,
    );
    if (recorded === undefined || save.order !== answer.order) {
      this.#update();
    } else if (isFromEarlierPage || !isLast) {
      this.#showRecorded(item, [response]);
    } else {
      // The response names the file the kernel keeps, with its bytes.
      this.#showResponse(
        item,
        response,
        data === undefined ? undefined : withFileData(recorded, data),
      );
    }
  }

  /**
   * The revision of the item that a save of `answer` is based on, or
   * `undefined` where the answer gives way to what the kernel has recorded: the
   * candidate gave that elsewhere, on another device or in another page, after
   * this one. The kernel does not say when a response was given, and so the
   * recorded one is compared with what stood in its place as this one was
   * given, and with the earlier ones that the device holds, of which the kernel
   * may have taken one whose acknowledgement was lost. An answer given just now
   * is later than any, and one to an item of which this page knows nothing is
   * sent for the kernel to say whether the item has changed.
   */
  async #basis(answer: Answer): Promise<number | undefined> {
    const { item, response } = answer;
    const save = newest(answer)?.save;
    const isEmpty = save?.value === undefined && save?.state === undefined;
    if (save === undefined || isEmpty || !isLate(answer)) {
      return this.#revisionOf(item);
    }
    const signal = this.#requests.resuming;
    if (this.#recorded.get(item)?.isOutdated === true) {
      // A save of nothing is acknowledged with what is recorded.
      const nothing = {
        save: saveIdentifier(),
        revision: this.#revisionOf(item),
        responses: {},
      };
      this.#learn(await this.#client.save(item, nothing, { signal }));
    }
    // Where the item changes from here on, the kernel refuses the save as based
    // on an old revision, and the answer is compared again.
    const revision = this.#revisionOf(item);
    const recorded = this.#recorded.get(item)?.responses[response];
    if (
      recorded === undefined ||
      (fileMember(recorded, "id") === undefined && isSame(save.value, recorded))
    ) {
      return revision;
    }
    const held = await this.#saves.heldUntil(save);
    if (held.some(({ replaces }) => isSame(replaces, recorded))) {
      return revision;
    }
    for (const { id, value } of held) {
      if (isSame(value, recorded) && (await this.#isTaken(item, id, signal))) {
        return revision;
      }
    }
    return undefined;
  }

  /**
   * Whether the kernel has taken the save `id` of `item`, which has changed:
   * it acknowledges one it knows whatever revision is stated, and refuses any
   * other that is based on the first.
   */
  async #isTaken(
    item: ItemKey,
    id: SaveId,
    signal: AbortSignal,
  ): Promise<boolean> {
    try {
      const nothing = { save: id, revision: 0, responses: {} };
      await this.#client.save(item, nothing, { signal });
      return true;
    } catch (error) {
      if (refusalCode(error) !== "stale_revision") {
        throw error;
      }
      return false;
    }
  }

  /**
   * Has `answer` give way to the response the kernel has recorded, and tells
   * so unless it holds states alone.
   */
  async #giveWay(answer: Answer): Promise<void> {
    const { item, response } = answer;
    const value = responsesOf(answer.versions).at(-1)?.save.value;
    const { refusals } = this.#snapshot;
    const dropping = this.#saves.drop(answer);
    // At once, so that nothing more is given on top of the answer dropped.
    this.#showRecorded(item, [response], {
      refusals:
        value === undefined
          ? refusals
          : [...refusals, { item, response, value, problem: undefined }],
    });
    await dropping;
  }

  /** The answer whose file is being sent, if one is. */
  get #upload(): Answer | undefined {
    const { answer, version } = this.#delivery ?? {};
    return fileMember(version?.save.value, "data") !== undefined
      ? answer
      : undefined;
  }

  /**
   * Gives up the files held for the items that `isClosed` names, which take no
   * answer any more: of each remains the identifier of its save, by which the
   * kernel tells whether it took it.
   */
  #giveUpFiles(isClosed: (item: ItemKey) => boolean): void {
    if (this.#upload !== undefined && isClosed(this.#upload.item)) {
      this.#delivery?.ending.abort();
    }
    for (const version of this.#saves.files) {
      if (isClosed(version.save.item)) {
        version.save = emptied(version.save);
      }
    }
  }

  /**
   * Has `send` send a change to `item`, based on the latest revision known of
   * the item's session, until the kernel acknowledges or refuses it, or
   * `ending`, if any, is aborted: again at once where another connection has
   * changed the session since. It may send nothing.
   */
  #change<Saved extends SavedResponses | undefined>(
    item: ItemKey,
    send: (signal: AbortSignal) => Promise<Saved>,
    ending?: AbortSignal,
  ): Promise<Saved> {
    return this.#requests.send(
      async (signal) => {
        while (this.#takesNoChange && !this.#isClosed()) {
          await this.#requests.resumed();
        }
        for (;;) {
          try {
            const saved = await send(signal);
            if (saved !== undefined) {
              this.#learn(saved);
            }
            return saved;
          } catch (error) {
            if (refusalCode(error) === "attempt_suspended") {
              this.#refusedAt = this.#version;
              this.#takesNoChange = this.#isSuspended;
            }
            if (
              !(error instanceof ProblemError) ||
              error.problem.code !== "stale_revision" ||
              error.problem.current_revision === undefined
            ) {
              throw error;
            }
            this.#recorded.set(item, {
              version: this.#version,
              responses: {},
              ...this.#recorded.get(item),
              revision: error.problem.current_revision,
              isOutdated: true,
            });
          }
        }
      },
      isRefusedChange,
      ending,
    );
  }

  /** The latest revision known of the session of `item`. */
  #revisionOf(item: ItemKey): number {
    return this.#recorded.get(item)?.revision ?? 0;
  }

  /**
   * Adopts `saved`, the kernel's acknowledgement of a change, and shows the
   * responses that have changed since it last told them, but for those that
   * the candidate has given here and that are not saved yet.
   */
  #learn(saved: SavedResponses): void {
    const { item, version, revision, responses } = saved;
    const before = this.#recorded.get(item)?.responses ?? {};
    this.#recorded.set(item, { version, revision, responses });
    const changed = (Object.keys(responses) as ResponseId[]).filter(
      (response) =>
        !isSame(before[response], responses[response]) &&
        !this.#saves.holds(item, response),
    );
    this.#showRecorded(item, changed, {
      ...this.#labelled(saved),
      // Last, as a break that has started takes the item away.
      ...this.#adopted(saved),
    });
  }

  /**
   * Shows `change`, and the responses `changed` as the kernel has recorded
   * them, where `item` is on screen. Its acknowledgements carry no state,
   * without which a portable custom interaction would show its own answer
   * beside another's: its item is retrieved again.
   */
  #showRecorded(
    item: ItemKey,
    changed: readonly ResponseId[],
    change: Partial<Snapshot> = {},
  ): void {
    const { item: view, responses } = { ...this.#snapshot, ...change };
    if (view?.item !== item) {
      this.#update(change);
      return;
    }
    const recorded = this.#recorded.get(item)?.responses ?? {};
    const portable = new Set(
      view.portable_custom_interactions.map(
        ({ response_identifier }) => response_identifier as ResponseId,
      ),
    );
    const shown = Object.entries(recorded).filter(
      ([response]) =>
        changed.includes(response as ResponseId) &&
        !portable.has(response as ResponseId),
    );
    if (changed.some((response) => portable.has(response))) {
      this.#renew();
    }
    this.#update({
      ...change,
      responses: { ...responses, ...Object.fromEntries(shown) },
    });
  }

  /** Resolves once the attempt is not suspended, or the controller is closed. */
  async #untilResumed(): Promise<void> {
    while (this.#isSuspended && !this.#isClosed()) {
      await this.#requests.resumed();
    }
  }

  /**
   * The item on screen with the labels of its chosen choices that `saved`,
   * the kernel's acknowledgement of a change to it, gives, as its moves give
   * those of the others; no change for another item.
   */
  #labelled(saved: SavedResponses): Partial<Snapshot> {
    const { item: view } = this.#snapshot;
    if (view?.item !== saved.item) {
      return {};
    }
    const others = Object.entries(view.moves.chosen_labels).filter(
      ([key]) => key !== view.item,
    );
    const chosen = Object.fromEntries(
      saved.chosen_labels === undefined
        ? others
        : [...others, [view.item, saved.chosen_labels]],
    );
    return {
      item: { ...view, moves: { ...view.moves, chosen_labels: chosen } },
    };
  }

  /**
   * Shows how the saves stand, and `value`, if any, as `response` while
   * `item` is on screen.
   */
  #showResponse(
    item: ItemKey,
    response: ResponseId,
    value: QtiValue | undefined,
  ): void {
    const { item: view, responses } = this.#snapshot;
    this.#update(
      value !== undefined && view?.item === item
        ? { responses: { ...responses, [response]: value } }
        : {},
    );
  }

  /** Shows the constraints that `error` says the responses break, if any. */
  #showBrokenConstraints(error: unknown): void {
    if (
      error instanceof ProblemError &&
      error.problem.code === "invalid_response"
    ) {
      this.#update({ brokenConstraints: brokenConstraints(error.problem) });
    }
  }

  /**
   * Keeps a waiting request for the attempt's state open until the attempt
   * is completed, and adopts each state the kernel reports, without waiting
   * for its item, which may wait for the end of a suspension that only the next
   * request tells of. It waits on the version these requests told of last: the
   * answer to a save may tell of a later one, whose item is still to be
   * retrieved. After a request that failed or was given up, one asks without
   * waiting, whose answer tells that the connection is back, and what time is
   * left.
   */
  async #follow(): Promise<void> {
    let seen: number | undefined = this.#version;
    try {
      while (this.#snapshot.state !== "completed") {
        const status = await this.#requests.send((signal) => {
          const wait =
            seen === undefined
              ? undefined
              : {
                  seen,
                  seconds:
                    this.#isSuspended || this.#snapshot.item === undefined
                      ? IDLE_WAIT_SECONDS
                      : MAX_WAIT_SECONDS,
                };
          seen = undefined;
          return this.#client.state(wait, { signal });
        }, isRefusedRetrieval);
        seen = status.version;
        this.#adopt(status).catch((error: unknown) => this.#fail(error));
      }
    } catch (error) {
      this.#fail(error);
    }
  }

  /**
   * Adopts the state and the position `status` reports. A new position is
   * adopted by presenting its item, and so is a change at the position on
   * screen, which may have closed its item.
   */
  async #adopt(status: AttemptStatus): Promise<void> {
    if (status.version < (this.#due ?? this.#version)) {
      return;
    }
    const { breaks, state, version } = status;
    const wasSuspended = this.#isSuspended;
    const tookNoChange = this.#takesNoChange;
    this.#isSuspended = state === "suspended";
    this.#takesNoChange =
      this.#isSuspended &&
      (breaks?.current !== undefined || version === this.#refusedAt);
    if (
      (wasSuspended && !this.#isSuspended) ||
      (tookNoChange && !this.#takesNoChange)
    ) {
      this.#requests.resume();
    }
    if (this.#isTakenBack(status)) {
      await this.#endBreak(status.breaks.current);
    } else if (status.state === "completed") {
      this.#complete(status);
    } else if (status.position === undefined) {
      // It awaits a stage of an adaptive section, or a test part's opening.
      this.#await(status);
    } else if (status.state === "in_progress" && !this.#shows(status)) {
      await this.#retrieve(status.version);
    } else {
      this.#update(this.#adopted(status));
      if (status.breaks?.current !== undefined) {
        this.#retrieveNone();
      }
    }
  }

  /** Whether `status` tells of a break that nobody waits for any more. */
  #isTakenBack(
    status: AttemptStatus,
  ): status is AttemptStatus & { breaks: { current: SaveId } } {
    const current = status.breaks?.current;
    return current !== undefined && this.#breaksTakenBack.has(current);
  }

  /**
   * Whether the item on screen is as the attempt has it at `status`: at its
   * position, and no older. A suspension and its end leave the item as it is.
   */
  #shows({ position, version }: AttemptStatus): boolean {
    const { item, state } = this.#snapshot;
    return (
      item !== undefined &&
      item.item === position &&
      (state === "suspended" || item.version >= version)
    );
  }

  /**
   * Adopts the timers `status` reports, and returns the change that shows
   * its state: none when a later version has been adopted, as when the
   * answer to a save sent before a suspension arrives after it, and none for a
   * break that nobody waits for, which is about to end.
   */
  #adopted(status: AttemptStatus): Partial<Snapshot> {
    if (status.version < this.#version || this.#isTakenBack(status)) {
      return {};
    }
    this.#countdown.report(
      status,
      status.version === this.#version,
      secondsOnWay(status),
    );
    this.#version = status.version;
    const current = status.breaks?.current;
    if (current === this.#breakAskedFor) {
      this.#breakAskedFor = undefined;
    } else if (status.state !== "in_progress") {
      // Another page's break has started, or the attempt is suspended or over.
      this.#forgetBreak();
    }
    return {
      ...(current === undefined ? {} : NO_ITEM),
      state: status.state,
      positionChange: status.position_change,
      isAwaitingStage: status.awaiting_stage,
      status,
      timeWarningMinutes: status.time_warning_minutes,
    };
  }

  /**
   * Shows where the attempt stands: its item, or its state where the kernel
   * refuses the item, as none is on screen.
   */
  async #showPosition(signal: AbortSignal): Promise<void> {
    try {
      this.#present(await this.#client.item({ signal }));
    } catch (error) {
      if (!(error instanceof ProblemError) || error.status !== 409) {
        throw error;
      }
      const status = await this.#client.state(undefined, { signal });
      if (status.state === "in_progress" && status.position !== undefined) {
        // It has gone on since the refusal.
        throw error;
      }
      await this.#adopt(status);
    }
  }

  /**
   * Shows `view` as the item on screen, the responses not yet saved over
   * those the kernel recorded, unless it is out of date: the attempt has gone
   * on since to another item, or to none, as on a break, or the kernel has
   * saved a response that the view lacks. At a later version of the attempt a
   * lower revision is no older: the kernel went back to a backup.
   */
  #present(view: ItemView): void {
    const { item } = view;
    const { item: shown, status, breaks } = this.#snapshot;
    const told = this.#recorded.get(item);
    if (
      view.version < (shown?.version ?? 0) ||
      (told !== undefined &&
        view.version <= told.version &&
        view.revision < told.revision) ||
      (view.version < this.#version &&
        (status?.position === undefined || breaks?.state === "running"))
    ) {
      return;
    }
    this.#recorded.set(item, {
      version: view.version,
      revision: view.revision,
      responses: view.responses,
    });
    const { responses, states } = presented(
      view,
      this.#saves.answers,
      this.#snapshot.responses,
    );
    const isClosed = view.item_state === "closed";
    const open = [item, ...view.moves.items].filter(
      (key) => key !== item || !isClosed,
    );
    this.#saves.keepOpen(open);
    this.#update({
      ...this.#adopted(view),
      item: view,
      responses,
      states,
      comment: view.comment,
      ...(this.#snapshot.item?.item === item ? {} : { brokenConstraints: {} }),
    });
    if (this.#due !== undefined && view.version >= this.#due) {
      this.#due = undefined;
    }
    this.#scheduleRenewal(view);
    if (isClosed || view.position_change === "time_limit_elapsed") {
      this.#giveUpFiles((item) => !open.includes(item));
    }
  }

  /**
   * Shows no item until the kernel reports the position at which the next
   * stage of an adaptive section starts, or the awaited test part opens.
   */
  #await(status: AttemptStatus): void {
    this.#update({ ...this.#adopted(status), ...NO_ITEM });
    this.#retrieveNone();
  }

  /** Shows the attempt completed, and its review once it arrives. */
  #complete(status: AttemptStatus): void {
    if (this.#snapshot.state === "completed") {
      return;
    }
    this.#saves.keepOpen([]);
    this.#update({
      ...this.#adopted(status),
      ...NO_ITEM,
      state: "completed",
    });
    this.#highlights = [];
    this.#retrieveNone();
    // Both report their failures in the snapshot.
    void this.#forgetHeld();
    void this.#retrieveReview();
  }

  /**
   * Has the device forget the responses and the highlights it holds. Resolves
   * once it has the responses, for which it is given a limited time.
   */
  async #forgetHeld(): Promise<void> {
    this.#giveUpFiles(() => true);
    // Nobody waits for the code of highlights to load. A device that keeps one
    // that it cannot remove removes it as the next attempt opens.
    void this.highlights()
      .then((highlighting) => highlighting.forget())
      .catch(() => undefined);
    await this.#saves.clear();
  }

  async #retrieveReview(): Promise<void> {
    try {
      const review = await this.#requests.send(
        (signal) => this.#client.review({ signal }),
        isRefusedRetrieval,
      );
      this.#update({ review });
    } catch (error) {
      this.#fail(error);
    }
  }

  /**
   * Retrieves the item at the candidate's position until it is shown as of
   * `version`, or none is to be shown.
   */
  #retrieve(version: number): Promise<void> {
    if (version > (this.#due ?? -1)) {
      this.#due = version;
      this.#raising.abort();
      this.#raising = new AbortController();
    }
    this.#retrieval ??= this.#retrieveDue();
    return this.#retrieval;
  }

  /**
   * Retrieves the item while it is due. It waits for no change, which may hang
   * or take minutes while the time of the next question runs. An answer that is
   * older than what is due counts as a failure, so that no kernel, as one that
   * went back to a backup, is asked without a pause. A newer state ends the
   * pause, and the count begins anew.
   */
  async #retrieveDue(): Promise<void> {
    let failures = 0;
    let due: number | undefined;
    try {
      while (this.#due !== undefined) {
        failures = this.#due === due ? failures : 0;
        due = this.#due;
        await this.#requests.send(async (signal) => {
          await this.#untilResumed();
          await Promise.race([
            this.#moving,
            pause(MOVE_WAIT_MILLISECONDS, [this.#closing.signal]),
          ]);
          if (this.#due !== undefined) {
            this.#present(await this.#client.item({ signal }));
          }
        }, isRefusedRetrieval);
        if (this.#due === due) {
          failures += 1;
          await pause(
            pauseBeforeRetry(failures, 0, this.#countdown.untilNextZero),
            [this.#requests.resuming, this.#raising.signal],
          );
        }
      }
    } finally {
      this.#retrieval = undefined;
    }
  }

  /** Has no item retrieved, as none is to be shown. */
  #retrieveNone(): void {
    clearTimeout(this.#renewal);
    this.#due = undefined;
  }

  /** Retrieves the item on screen again, for what a retrieval alone brings. */
  #renew(): void {
    this.#retrieve(this.#version).catch((error: unknown) => this.#fail(error));
  }

  /**
   * Schedules the renewal of `view`, the item just arrived, for when half the
   * time its asset URLs remain valid has passed, in place of the one scheduled
   * before. A timer counts that time, so no clock of the device is compared
   * with the kernel's.
   */
  #scheduleRenewal(view: ItemView): void {
    clearTimeout(this.#renewal);
    if (this.#isClosed()) {
      return;
    }
    this.#renewal = setTimeout(
      () => this.#renew(),
      Math.min(
        (view.asset_urls_valid_seconds * 1000) / 2,
        MAX_TIMER_MILLISECONDS,
      ),
    );
  }

  /** Shows `error` as the failure, unless closing caused it. */
  #fail(error: unknown): void {
    if (!(error instanceof ControllerClosedError)) {
      this.#update({ failure: asError(error) });
    }
  }

  /**
   * The breaks as `status`, the kernel's last report, has them, with the one
   * the candidate asks for.
   */
  #breaks(status: AttemptStatus | undefined): Breaks | undefined {
    if (status?.breaks === undefined) {
      return undefined;
    }
    return {
      state:
        status.breaks.current !== undefined
          ? "running"
          : this.#breakAskedFor !== undefined
            ? "asked_for"
            : "none",
      secondsLeft: this.#countdown.leftForBreaks,
    };
  }

  /**
   * Replaces the snapshot with one that applies `change` and shows the saves
   * and the timers as they stand, and tells every listener.
   */
  #update(change: Partial<Snapshot> = {}): void {
    const next = { ...this.#snapshot, ...change };
    this.#snapshot = {
      ...next,
      ...this.#saves.shown(next.item?.item),
      timers: this.#countdown.timers,
      untilDeliveryEnd: this.#countdown.untilDeliveryEnd,
      deliveryEndComesFirst: next.status?.delivery_end_comes_first ?? false,
      untilOpening: this.#countdown.untilOpening,
      breaks: this.#breaks(next.status),
      highlights: next.item === undefined ? [] : this.#highlights,
    };
    for (const listener of this.#listeners) {
      listener(this.#snapshot);
    }
  }
}
