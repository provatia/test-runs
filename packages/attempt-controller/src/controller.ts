import {
  type AttemptStatus,
  CandidateClient,
  type Connection,
  type FileId,
  type ItemKey,
  type ItemView,
  MAX_WAIT_SECONDS,
  ProblemError,
  type QtiValue,
  type ResponseId,
  type SavedResponses,
  type SaveId,
  UnexpectedResponseError,
} from "@provatia/kernel-client";

import { Countdown } from "./countdown.js";
import {
  asError,
  ControllerClosedError,
  NoItemOnScreenError,
  OtherItemOnScreenError,
  UnsentResponseError,
} from "./errors.js";
import {
  base64,
  fileData,
  fileReference,
  givenFile,
  withFileData,
} from "./file-response.js";
import type { Highlighting } from "./highlight-holding.js";
import type { Highlight } from "./highlights.js";
import {
  brokenConstraints,
  NO_ITEM,
  playsOf,
  presented,
} from "./item-on-screen.js";
import {
  isAnswer,
  isRefusedChange,
  isRefusedRetrieval,
  RepeatedRequests,
} from "./repeated-requests.js";
import { saveIdentifier, SaveQueue } from "./save-queue.js";
import { deviceStore, type HeldSave, type SaveStore } from "./save-store.js";
import type { Breaks, Snapshot } from "./snapshot.js";

/**
 * The minutes before the end of a time limit at which the candidate is
 * warned, until the kernel states its delivery's, as it does unless told
 * otherwise (`specs/kernel/deliveries` "Time warning minutes").
 */
const DEFAULT_WARNING_MINUTES = 5;

/**
 * Maximum delay a timer keeps: the HTML standard takes a timer's delay
 * as a WebIDL `long`, and Node.js sets a longer delay to 1 ms. A retrieval
 * due later is scheduled for this delay, and runs early.
 */
const MAX_TIMER_MILLISECONDS = 2_147_483_647;

/**
 * A move the candidate asks for.
 */
export type Move =
  | { readonly move: "next" }
  | { readonly move: "previous" }
  | { readonly move: "item"; readonly item: ItemKey }
  | { readonly move: "end_test_part" };

/** Whether `error` refuses a change to an item that has changed since. */
function isOvertaken(error: unknown): boolean {
  return (
    error instanceof ProblemError &&
    (error.problem.code === "stale_revision" ||
      error.problem.code === "item_not_open")
  );
}

/**
 * Whether `error` refuses a move, or the item, as the attempt shows none: it
 * has ended, or awaits a stage or a test part.
 */
function isMovedOn(error: unknown): boolean {
  return (
    error instanceof ProblemError &&
    (error.problem.code === "attempt_not_in_progress" ||
      error.problem.code === "awaiting_stage" ||
      error.problem.code === "awaiting_opening")
  );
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
}

/**
 * An attempt, run through the candidate endpoints of the kernel with no
 * interface and no DOM, and exposed as a {@link Snapshot}.
 *
 * The candidate's operations reach the kernel one after another, in the
 * order they are given. A response shows at once and is sent until the
 * kernel acknowledges or refuses it, through a closed page if need be, as
 * {@link SaveQueue} holds it; a play and a comment are sent in the same way
 * and not held on the device, and so are a move, a submission, and the end.
 *
 * The kernel decides where the attempt stands. Its state, position, and
 * timers arrive with every answer, and with those of the waiting request
 * that is open as long as the attempt is; the latest version wins:
 *
 * ```mermaid
 * stateDiagram-v2
 *   [*] --> Item: #present
 *   [*] --> Suspended: #begin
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
  readonly #requests = new RepeatedRequests(this.#closing.signal, (outcome) => {
    const isConnected = outcome !== "unanswered";
    const isUnavailable = outcome === "unavailable";
    const isTenantSuspended = outcome === "tenant_suspended";
    if (
      this.#snapshot.isConnected !== isConnected ||
      this.#snapshot.isUnavailable !== isUnavailable ||
      this.#snapshot.isTenantSuspended !== isTenantSuspended
    ) {
      this.#update({ isConnected, isUnavailable, isTenantSuspended });
    }
  });
  readonly #countdown = new Countdown(() => {
    this.#update();
  });
  /** The latest revision known of each presented item's session. */
  readonly #revisions = new Map<ItemKey, number>();
  #snapshot: Snapshot;
  /** The latest version of the attempt's state adopted. */
  #version = -1;
  /** The operations given so far, which run one after another. */
  #operations: Promise<void> = Promise.resolve();
  /**
   * Whether the kernel last told of a suspension, a client's or a break, until
   * whose end it refuses every change. The snapshot may show it for longer:
   * until the item is retrieved, which waits for the changes held.
   */
  #isSuspended = false;
  /** The item on screen as it was retrieved, whatever was changed since. */
  #retrieved: ItemView | undefined;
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
   * The break the candidate last asked for, by the save identifier of its
   * request, until it starts, and whether they have taken that back.
   */
  #breakAskedFor:
    { readonly save: SaveId; readonly isTakenBack: boolean } | undefined;
  /** Whether {@link AttemptController.reconnect} asks for the state. */
  #isReturning = false;

  private constructor(client: CandidateClient, store: SaveStore) {
    this.#client = client;
    this.#saves = new SaveQueue(client.attempt, store, (failure) => {
      this.#update({ failure });
    });
    this.#snapshot = {
      ...NO_ITEM,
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
      untilOpening: undefined,
      breaks: undefined,
      timeWarningMinutes: DEFAULT_WARNING_MINUTES,
      saves: {},
      isHolding: false,
      hasUnstored: false,
      hasUnsent: false,
      hasRefused: false,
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
    }: OpenOptions = {},
  ): Promise<AttemptController> {
    // What is no URL throws here, as no repeat mends it.
    const baseUrl = new URL(connection.baseUrl);
    const client = await new RepeatedRequests(signal, () => undefined).send(
      () => CandidateClient.connect({ ...connection, baseUrl }, { signal }),
      isAnswer,
    );
    const controller = new AttemptController(client, store);
    signal.addEventListener(
      "abort",
      () => {
        controller.close();
      },
      { once: true },
    );
    let isBegun = false;
    await controller.#saves.load((late) => {
      if (isBegun) {
        controller.#sendAgain(late);
        controller.#update();
      }
    });
    await controller.#begin();
    isBegun = true;
    controller.#sendAgain(controller.#saves.unsettled);
    // #follow reports its failure in the snapshot.
    void controller.#follow();
    return controller;
  }

  /** The attempt as it stands. */
  get snapshot(): Snapshot {
    return this.#snapshot;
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
   * portable custom interaction reports with it. The snapshot shows it at
   * once as `accepted`, as `held` once it is stored on the device, and as
   * `saved` once the kernel acknowledges it. A value that holds a file, as
   * `fileValue` gives one, is uploaded, and then names the candidate file by
   * its `id`.
   *
   * A response to an item shown before, as text typed until the next item
   * arrived, is sent like any other, and the kernel decides whether that item
   * still takes it; a refusal is one of the snapshot's `refusals`. One given
   * during a break, or while a client has the attempt suspended, is held, and
   * saved once the attempt goes on.
   *
   * Throws a {@link NoItemOnScreenError} or an {@link OtherItemOnScreenError}
   * for an item that has not been shown, holding and sending nothing.
   */
  respond(
    item: ItemKey,
    response: ResponseId,
    value: QtiValue,
    state?: string,
  ): void {
    const { item: view, responses, states, brokenConstraints } = this.#snapshot;
    this.#requireShown(item);
    const save = this.#saves.give({ item, response, value, state });
    this.#update(
      view?.item === item
        ? {
            responses: { ...responses, [response]: value },
            states:
              state === undefined ? states : { ...states, [response]: state },
            brokenConstraints: Object.fromEntries(
              Object.entries(brokenConstraints).filter(
                ([name]) => name !== response,
              ),
            ),
          }
        : {},
    );
    // The device keeps nothing of an attempt that has ended, whose refusal of
    // the response follows at once.
    const held =
      this.#snapshot.state === "completed"
        ? Promise.resolve()
        : this.#saves.hold(save).then(() => {
            this.#update();
          });
    this.#send(save, held);
  }

  /**
   * Counts a play of the media interaction bound to `response` of `item`.
   * The snapshot shows it counted at once, and the count before it again if
   * the kernel refuses the play, as one beyond `max-plays`, for which the
   * result rejects. Rejects too where {@link AttemptController.respond}
   * throws.
   */
  async play(item: ItemKey, response: ResponseId): Promise<void> {
    this.#requireOnScreen(item);
    const save = saveIdentifier();
    const before = this.#snapshot.responses[response];
    const played: QtiValue = { base: { integer: playsOf(before) + 1 } };
    this.#showResponse(item, response, played);
    await this.#enqueue(async () => {
      try {
        const counted = await this.#change(item, (revision, signal) =>
          this.#client.play(item, { response, save, revision }, { signal }),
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
   * kernel's refusal, and where `respond` throws.
   */
  async comment(item: ItemKey, comment: string): Promise<void> {
    this.#requireShown(item);
    const save = saveIdentifier();
    await this.#enqueue(async () => {
      const saved = await this.#change(item, (revision, signal) =>
        this.#client.comment(item, { save, revision, comment }, { signal }),
      );
      if (this.#snapshot.item?.item === item) {
        this.#update({ comment: saved.comment });
      }
    });
  }

  /**
   * The operations on the candidate's highlights and notes, once their
   * code has loaded, which it does at the first call; the snapshot shows
   * those the device holds soon after. They send nothing.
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
          fail: (error) => {
            this.#fail(error);
          },
          isCompleted: () => this.#snapshot.state === "completed",
        }),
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
   * longer sent.
   *
   * A move that gets no answer is sent again under its first identifier, so
   * that one whose answer was lost moves the candidate once; a response given
   * meanwhile is sent before it.
   */
  navigate(move: Move): Promise<void> {
    const from = this.#snapshot.item?.item;
    const save = saveIdentifier();
    let isRepeated = false;
    return this.#repeat(async (signal) => {
      if (from === undefined) {
        throw new NoItemOnScreenError();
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
        } else if (outcome.state === "completed") {
          this.#complete(outcome);
        } else {
          this.#await(outcome);
        }
      } catch (error) {
        this.#showBrokenConstraints(error);
        if (
          !isMovedOn(error) &&
          !(
            error instanceof ProblemError &&
            error.problem.code === "stale_position"
          )
        ) {
          isRepeated ||= !isAnswer(error);
          throw error;
        }
        await this.#showPosition(signal);
      }
    });
  }

  /**
   * Submits the item on screen, once the responses given before are saved:
   * through the end-attempt interaction bound to `interaction`, where one is
   * given, whose response the submission sets to true. Rejects as
   * {@link AttemptController.navigate} does, and where something else has
   * changed the item since, as another page: the snapshot then shows the item
   * as it stands.
   */
  submit(interaction?: ResponseId): Promise<void> {
    const item = this.#snapshot.item?.item;
    const save = saveIdentifier();
    return this.#repeat(async (signal) => {
      this.#requireSent(item);
      try {
        await this.#client.submit(
          item,
          {
            save,
            revision: this.#revisions.get(item) ?? 0,
            ...(interaction === undefined ? {} : { interaction }),
          },
          { signal },
        );
      } catch (error) {
        this.#showBrokenConstraints(error);
        if (isOvertaken(error)) {
          await this.#showPosition(signal);
        }
        throw error;
      }
      this.#update({ brokenConstraints: {} });
      this.#present(await this.#client.item({ signal }));
    });
  }

  /**
   * Ends the attempt, once the operations given before are applied. Rejects
   * with an {@link UnsentResponseError} while a response to any item is held
   * and no longer sent.
   */
  end(): Promise<void> {
    return this.#repeat(async (signal) => {
      if (this.#saves.hasUnsent()) {
        throw new UnsentResponseError();
      }
      try {
        this.#complete(await this.#client.end({ signal }));
      } catch (error) {
        // Ended before, as by a request whose answer was lost.
        if (
          !(error instanceof ProblemError) ||
          error.problem.code !== "attempt_not_in_progress"
        ) {
          throw error;
        }
        this.#complete(await this.#client.state(undefined, { signal }));
      }
    });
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
    this.#breakAskedFor = { save, isTakenBack: false };
    this.#update();
    let status: AttemptStatus | undefined;
    try {
      await this.#repeat(async (signal) => {
        if (this.#isAskedFor(save)) {
          status = await this.#client.takeBreak({ save }, { signal });
        }
      });
    } catch (error) {
      if (this.#isAskedFor(save)) {
        this.#breakAskedFor = undefined;
        this.#update();
      }
      throw error;
    }
    if (status !== undefined) {
      await this.#adopt(status);
    }
  }

  /**
   * Takes back the request for a break that has not started. One that the
   * kernel has started, though its answer has not arrived, ends as soon as
   * the snapshot learns of it.
   */
  takeBreakBack(): void {
    if (this.#breakAskedFor !== undefined) {
      this.#breakAskedFor = { ...this.#breakAskedFor, isTakenBack: true };
      this.#update();
    }
  }

  /**
   * Returns from the break the candidate is on, after which the snapshot
   * shows the item again; does nothing where they are on none. Where a client
   * has suspended the attempt meanwhile, or it has ended, the snapshot shows
   * that instead.
   */
  async returnFromBreak(): Promise<void> {
    const current = this.#snapshot.status?.breaks?.current;
    if (current === undefined) {
      return;
    }
    // Not after the operations given before: a save refused for the break
    // waits among them for its end.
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

  /**
   * Sends again at once what waits to be sent again, and asks where the attempt
   * stands, as a host does when the device says that it is online, or shows its
   * page again: the clock the times are counted by may have stood still while
   * the device slept, and the waiting request tells of no change.
   */
  reconnect(): void {
    this.#requests.resume();
    if (!this.#isReturning && this.#snapshot.state !== "completed") {
      this.#isReturning = true;
      this.#requests
        .send(async (signal) => {
          await this.#adopt(await this.#client.state(undefined, { signal }));
        }, isRefusedRetrieval)
        .catch((error: unknown) => {
          this.#fail(error);
        })
        .finally(() => {
          this.#isReturning = false;
        });
    }
  }

  /**
   * Stops following the attempt: the requests on their way are aborted, and
   * the pending operations reject with a {@link ControllerClosedError}. What
   * the kernel has not acknowledged stays held on the device.
   */
  close(): void {
    this.#closing.abort();
    clearTimeout(this.#renewal);
    this.#countdown.stop();
  }

  /** Whether the break that `save` asks for is still asked for. */
  #isAskedFor(save: SaveId): boolean {
    return (
      this.#breakAskedFor?.save === save && !this.#breakAskedFor.isTakenBack
    );
  }

  #isClosed(): boolean {
    return this.#closing.signal.aborted;
  }

  /** Requires `item` to be the one on screen. */
  #requireOnScreen(item: ItemKey): void {
    const { item: view } = this.#snapshot;
    if (view === undefined) {
      throw new NoItemOnScreenError();
    }
    if (view.item !== item) {
      throw new OtherItemOnScreenError(item, view.item);
    }
  }

  /** Requires `item` to be one that has been shown. */
  #requireShown(item: ItemKey): void {
    // Each item shown has a revision.
    if (!this.#revisions.has(item)) {
      this.#requireOnScreen(item);
    }
  }

  /**
   * Requires `item`, the one on screen as it was asked to be left, to be one
   * whose responses leaving it would not leave unsent.
   */
  #requireSent(item: ItemKey | undefined): asserts item is ItemKey {
    if (item === undefined) {
      throw new NoItemOnScreenError();
    }
    if (this.#saves.hasUnsent(item)) {
      throw new UnsentResponseError();
    }
  }

  /**
   * Runs `operation`, given the signal that closing aborts, after the
   * operations given before it.
   */
  #enqueue(operation: (signal: AbortSignal) => Promise<void>): Promise<void> {
    const result = this.#operations.then(async () => {
      if (this.#isClosed()) {
        throw new ControllerClosedError();
      }
      try {
        await operation(this.#closing.signal);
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
   * is sent.
   */
  #repeat(operation: (signal: AbortSignal) => Promise<void>): Promise<void> {
    return this.#requests.send(() => this.#enqueue(operation), isAnswer);
  }

  /**
   * Delivers `save`, which `isFromEarlierPage` says another page may have
   * sent, after `held`, its writing to the device.
   */
  #send(save: HeldSave, held: Promise<void>, isFromEarlierPage = false): void {
    this.#enqueue(async (signal) => {
      await held;
      await this.#deliver(save, isFromEarlierPage, signal);
    }).catch((error: unknown) => {
      this.#fail(error);
    });
  }

  /** Sends `saves`, which the page that held them may have sent. */
  #sendAgain(saves: readonly HeldSave[]): void {
    for (const save of saves) {
      this.#send(save, Promise.resolve(), true);
    }
  }

  /**
   * Sends `save` until the kernel acknowledges or refuses it: a file it
   * holds as an upload, and any other response in a save. Where another page
   * has given a later response since the kernel applied `save`, the
   * acknowledgement carries that one, and the snapshot shows it: with its
   * state, once the item is retrieved again, where a portable custom
   * interaction gave it.
   */
  async #deliver(
    save: HeldSave,
    isFromEarlierPage: boolean,
    signal: AbortSignal,
  ): Promise<void> {
    const { id, item, response, value, state } = save;
    const file = givenFile(value);
    let stated = 0;
    let saved: SavedResponses;
    try {
      saved = await this.#change(item, (revision) => {
        stated = revision;
        return file === undefined
          ? this.#client.save(
              item,
              {
                save: id,
                revision,
                responses: { [response]: value },
                ...(state === undefined
                  ? {}
                  : { states: { [response]: state } }),
              },
              { signal },
            )
          : this.#client.upload(
              item,
              {
                response,
                save: id,
                revision,
                ...(file.name === undefined ? {} : { name: file.name }),
              },
              file.file,
              { signal },
            );
      });
    } catch (error) {
      if (error instanceof UnexpectedResponseError) {
        this.#saves.stopSending(save);
      }
      // A new candidate session token may save the response yet, and so may
      // the attempt opened again, unless it is completed.
      if (!(error instanceof ProblemError) || error.status === 401) {
        if (
          this.#snapshot.state === "completed" &&
          !(error instanceof ControllerClosedError)
        ) {
          await this.#saves.settle(save, "refused");
        }
        throw error;
      }
      const { problem } = error;
      await this.#saves.settle(save, "refused");
      const { refusals, brokenConstraints: broken } = this.#snapshot;
      this.#update({
        refusals: [...refusals, { item, response, value, problem }],
        brokenConstraints:
          this.#snapshot.item?.item === item
            ? { ...broken, ...brokenConstraints(problem) }
            : broken,
      });
      if (
        problem.code === "attempt_not_in_progress" &&
        this.#snapshot.state !== "completed"
      ) {
        this.#complete(
          await this.#requests.send(
            () => this.#client.state(undefined, { signal }),
            isRefusedRetrieval,
          ),
        );
      }
      return;
    }
    await this.#saves.settle(save, "saved");
    const recorded = saved.responses[response];
    const data = fileData(value);
    if (recorded === undefined || !this.#saves.isLatest(save)) {
      this.#update();
    } else if (isFromEarlierPage || saved.revision !== stated + 1) {
      const retrieved = this.#retrieved;
      if (
        retrieved?.item === item &&
        retrieved.portable_custom_interactions.some(
          ({ response_identifier }) => response_identifier === response,
        )
      ) {
        // The acknowledgement carries no state, without which the
        // interaction would show its own answer beside the later one. #renew
        // reports its failure in the snapshot.
        void this.#renew(retrieved);
        this.#update();
        return;
      }
      this.#showResponse(item, response, recorded);
      const kept = fileReference(recorded);
      if (kept !== undefined && this.#snapshot.item?.item === item) {
        // #retrieveFile reports its failure in the snapshot.
        void this.#retrieveFile(item, response, kept);
      }
    } else {
      // Nothing has changed the item since `save`. The response names the
      // file the kernel keeps, with its bytes.
      this.#showResponse(
        item,
        response,
        data === undefined ? undefined : withFileData(recorded, data),
      );
    }
  }

  /**
   * Sends a change to `item` until the kernel acknowledges or refuses it,
   * based on the latest revision known of the item's session: the current
   * one where another connection has changed the session since.
   */
  #change(
    item: ItemKey,
    send: (revision: number, signal: AbortSignal) => Promise<SavedResponses>,
  ): Promise<SavedResponses> {
    let revision = this.#revisions.get(item) ?? 0;
    return this.#requests.send(async (signal) => {
      while (this.#isSuspended && !signal.aborted) {
        await this.#requests.resumed();
      }
      for (;;) {
        try {
          const saved = await send(revision, signal);
          this.#revisions.set(item, saved.revision);
          this.#update({ ...this.#adopted(saved), ...this.#labelled(saved) });
          return saved;
        } catch (error) {
          if (
            !(error instanceof ProblemError) ||
            error.problem.code !== "stale_revision" ||
            error.problem.current_revision === undefined
          ) {
            throw error;
          }
          revision = error.problem.current_revision;
        }
      }
    }, isRefusedChange);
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
   * Adopts where the attempt stands as it is opened: the view of an item
   * reports it, and the state where the kernel refuses the item as none is
   * on screen.
   */
  async #begin(): Promise<void> {
    let view: ItemView;
    try {
      view = await this.#requests.send(
        (signal) => this.#client.item({ signal }),
        isAnswer,
      );
    } catch (error) {
      if (!(error instanceof ProblemError) || error.status !== 409) {
        throw error;
      }
      await this.#adopt(
        await this.#requests.send(
          (signal) => this.#client.state(undefined, { signal }),
          isAnswer,
        ),
      );
      return;
    }
    this.#present(view);
  }

  /**
   * Keeps a waiting request for the attempt's state open until the attempt
   * is completed, and adopts each state the kernel reports. It waits on the
   * version these requests told of last: the answer to a save may tell of a
   * later one, whose item is still to be retrieved.
   */
  async #follow(): Promise<void> {
    let seen = this.#version;
    try {
      while (this.#snapshot.state !== "completed") {
        await this.#requests.send(async (signal) => {
          const status = await this.#client.state(
            { seen, seconds: MAX_WAIT_SECONDS },
            { signal },
          );
          await this.#adopt(status);
          seen = status.version;
        }, isRefusedRetrieval);
      }
    } catch (error) {
      this.#fail(error);
    }
  }

  /**
   * Adopts the state and the position `status` reports. A new position is
   * adopted by presenting its item, after the operations given before, and so
   * is a change at the position on screen, which may have closed its item.
   */
  async #adopt(status: AttemptStatus): Promise<void> {
    if (status.version < this.#version) {
      return;
    }
    const wasSuspended = this.#isSuspended;
    this.#isSuspended = status.state === "suspended";
    if (wasSuspended && !this.#isSuspended) {
      this.#requests.resume();
    }
    if (status.state === "completed") {
      this.#complete(status);
    } else if (status.position === undefined) {
      // It awaits a stage of an adaptive section, or a test part's opening.
      this.#await(status);
    } else if (status.state === "in_progress" && !this.#shows(status)) {
      await this.#enqueue(async (signal) => {
        // The answer to a move given before may have brought the item.
        if (this.#shows(status)) {
          this.#update(this.#adopted(status));
        } else {
          this.#present(await this.#client.item({ signal }));
        }
      });
    } else {
      this.#update(this.#adopted(status));
      if (status.breaks?.current !== undefined) {
        this.#scheduleRenewal(undefined);
        await this.#beginBreak(status.breaks.current);
      }
    }
  }

  /**
   * Takes the break `current`, whichever page asked for it, as the one asked
   * for here, and returns from it where the candidate has taken it back.
   */
  async #beginBreak(current: SaveId): Promise<void> {
    if (!(this.#breakAskedFor?.isTakenBack ?? false)) {
      this.#breakAskedFor = undefined;
    } else if (this.#breakAskedFor?.save === current) {
      this.#breakAskedFor = undefined;
      await this.returnFromBreak();
    }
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
   * answer to a save sent before a suspension arrives after it.
   */
  #adopted(status: AttemptStatus): Partial<Snapshot> {
    if (status.version < this.#version) {
      return {};
    }
    this.#version = status.version;
    this.#countdown.report(
      status.remaining_times,
      status.seconds_until_delivery_end,
      status.seconds_until_opening,
      status.breaks,
    );
    const isOnBreak = status.breaks?.current !== undefined;
    if (
      status.state !== "in_progress" &&
      !isOnBreak &&
      this.#breakAskedFor !== undefined
    ) {
      // Nobody waits for a break once the attempt is suspended or over.
      this.#breakAskedFor = { ...this.#breakAskedFor, isTakenBack: true };
    }
    return {
      ...(isOnBreak ? NO_ITEM : {}),
      state: status.state,
      positionChange: status.position_change,
      isAwaitingStage: status.awaiting_stage,
      status,
      timeWarningMinutes: status.time_warning_minutes,
    };
  }

  /** Shows where the attempt stands: its item, its end, or what it awaits. */
  async #showPosition(signal: AbortSignal): Promise<void> {
    try {
      this.#present(await this.#client.item({ signal }));
    } catch (error) {
      if (!isMovedOn(error)) {
        throw error;
      }
      const status = await this.#client.state(undefined, { signal });
      if (status.state === "completed") {
        this.#complete(status);
      } else if (status.position === undefined) {
        this.#await(status);
      } else {
        throw error;
      }
    }
  }

  /**
   * Shows `view` as the item on screen, the responses not yet saved over
   * those the kernel recorded, unless the kernel has reported since that the
   * attempt shows none, as on a break. A file the kernel holds keeps the bytes the snapshot
   * shows of it, as it never changes, or shows them once they are retrieved.
   */
  #present(view: ItemView): void {
    if (
      view.version < this.#version &&
      (this.#snapshot.status?.position === undefined ||
        this.#snapshot.breaks?.state === "running")
    ) {
      return;
    }
    const { item } = view;
    this.#revisions.set(item, view.revision);
    const { responses, states, missing } = presented(
      view,
      this.#saves.unsettled,
      this.#snapshot.responses,
    );
    this.#update({
      ...this.#adopted(view),
      item: view,
      responses,
      states,
      comment: view.comment,
      ...(this.#snapshot.item?.item === item ? {} : { brokenConstraints: {} }),
    });
    this.#scheduleRenewal(view);
    this.#giveUpUnsent([item, ...view.moves.items]);
    for (const [response, file] of missing) {
      // #retrieveFile reports its failure in the snapshot.
      void this.#retrieveFile(item, response, file);
    }
  }

  /**
   * Shows no item until the kernel reports the position at which the next
   * stage of an adaptive section starts, or the awaited test part opens.
   */
  #await(status: AttemptStatus): void {
    this.#update({ ...this.#adopted(status), ...NO_ITEM });
    this.#scheduleRenewal(undefined);
  }

  /** Shows the attempt completed, and its review once it arrives. */
  #complete(status: AttemptStatus): void {
    if (this.#snapshot.state === "completed") {
      return;
    }
    this.#update({
      ...this.#adopted(status),
      ...NO_ITEM,
      state: "completed",
    });
    this.#highlights = [];
    this.#scheduleRenewal(undefined);
    this.#giveUpUnsent([]);
    // Both report their failures in the snapshot.
    void this.#saves.clear();
    // A device that keeps a highlight it cannot remove removes it as the
    // next attempt opens.
    void this.highlights()
      .then((highlighting) => highlighting.forget())
      .catch(() => undefined);
    void this.#retrieveReview();
  }

  /**
   * Gives up the responses no longer sent but those to `open`, the items at
   * which the candidate can still give one again: held, they would keep the
   * attempt from ending.
   */
  #giveUpUnsent(open: readonly ItemKey[]): void {
    // A failure of the store is the snapshot's, and nothing else fails.
    void this.#saves.giveUpUnsent(open).then((isChanged) => {
      if (isChanged) {
        this.#update();
      }
    });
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
   * Retrieves `file`, which `response` to `item` refers to, and shows its
   * bytes in the response while it still refers to the file without them.
   */
  async #retrieveFile(
    item: ItemKey,
    response: ResponseId,
    file: FileId,
  ): Promise<void> {
    try {
      const data = await this.#requests.send(
        async (signal) => base64(await this.#client.file(file, { signal })),
        isRefusedRetrieval,
      );
      const shown = this.#snapshot.responses[response];
      if (shown !== undefined && fileReference(shown) === file) {
        this.#showResponse(item, response, withFileData(shown, data));
      }
    } catch (error) {
      this.#fail(error);
    }
  }

  /**
   * Schedules the retrieval of `view`, the item just arrived, if one is on
   * screen, for when half the time its asset URLs remain valid has passed, in
   * place of the one scheduled before. A timer counts that time, so no clock
   * of the device is compared with the kernel's.
   */
  #scheduleRenewal(view: ItemView | undefined): void {
    clearTimeout(this.#renewal);
    this.#retrieved = view;
    if (view === undefined || this.#isClosed()) {
      return;
    }
    this.#renewal = setTimeout(
      () => {
        // #renew reports its failure in the snapshot.
        void this.#renew(view);
      },
      Math.min(
        (view.asset_urls_valid_seconds * 1000) / 2,
        MAX_TIMER_MILLISECONDS,
      ),
    );
  }

  /** Retrieves the item on screen again, unless it was since `view`. */
  async #renew(view: ItemView): Promise<void> {
    try {
      // Each retrieval waits its turn among the operations, and the pauses
      // between them do not, so that no save or move waits for a pause.
      await this.#requests.send(
        () =>
          this.#enqueue(async (signal) => {
            if (this.#retrieved === view) {
              this.#present(await this.#client.item({ signal }));
            }
          }),
        isRefusedRetrieval,
      );
    } catch (error) {
      this.#fail(error);
    }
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
    const isAskedFor = this.#breakAskedFor?.isTakenBack === false;
    return {
      state:
        status.breaks.current !== undefined
          ? "running"
          : isAskedFor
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
    this.#countdown.run(next.state === "in_progress" && !this.#isClosed());
    this.#snapshot = {
      ...next,
      saves: this.#saves.states(next.item?.item),
      isHolding: this.#saves.unsettled.length > 0,
      hasUnstored: this.#saves.hasUnstored,
      hasUnsent: this.#saves.hasUnsent(),
      hasRefused: this.#saves.hasRefused,
      timers: this.#countdown.timers,
      untilDeliveryEnd: this.#countdown.untilDeliveryEnd,
      untilOpening: this.#countdown.untilOpening,
      breaks: this.#breaks(next.status),
      highlights: next.item === undefined ? [] : this.#highlights,
    };
    for (const listener of this.#listeners) {
      listener(this.#snapshot);
    }
  }
}
