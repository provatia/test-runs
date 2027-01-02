/**
 * A stand-in for the kernel that answers the candidate endpoints for an
 * attempt at two items as the requirements "Conflict detection" and "Saved
 * responses" of kernel/candidate-session state them, with a revision for each
 * item and every save identifier known again, and otherwise as a test scripts
 * it: it records answers of another device, moves the candidate, ends
 * the attempt, can be offline, hold changes until released, refuse saves,
 * uploads, plays, comments, and waiting requests, have a proxy refuse
 * uploads, fail retrievals of the item and of the review, report the time
 * left in timed units, have the attempt await the opening of a test part,
 * have it suspended, resumed, moved, or ended by another connection or by
 * the kernel itself, and grant the candidate breaks.
 */
import type {
  AttemptState,
  FileId,
  ItemKey,
  MoveCandidate,
  PositionChange,
  Problem,
  QtiValue,
  RemainingTime,
  ResponseId,
  ReturnFromBreak,
  SaveId,
  SubmitItem,
  Supports,
  TakeBreak,
} from "@provatia/kernel-client";
import { jsonResponse } from "@provatia/kernel-testing/responses";
import { eventWithinWait } from "@provatia/kernel-testing/waits";

import {
  AttemptController,
  type AwaitedTestPart,
  type NamedTestPart,
  type SaveStore,
} from "../src/index.ts";

/** The attempt the stand-in answers for. */
export const ATTEMPT = "att_06hzp1s9q4d4m8qz7v3d5r8tvw";

/** The item the attempt starts at. */
export const FIRST_ITEM = "I1" as ItemKey;

/** The item after it. */
export const SECOND_ITEM = "I2" as ItemKey;

/** The moves from `item`, one of the two, and to any of `items`. */
function movesFrom(item: ItemKey, items: readonly ItemKey[]) {
  return {
    next: item === FIRST_ITEM,
    previous: item === SECOND_ITEM,
    items,
    answered: [],
    chosen_labels: {},
    without_interaction: [],
    closed_unanswered: [],
    end_test_part: false,
    end_test: true,
    next_submits: false,
    next_needs_response: false,
    next_ends_test: false,
  };
}

/** The candidate session token the stand-in accepts. */
export const CANDIDATE_SESSION_TOKEN = `ten_06hzp1s2bq4m9c7xk3d5r8tvwa_${"b".repeat(64)}`;

/** The refusal of a request that needs the attempt in progress. */
export const NOT_IN_PROGRESS = {
  type: "about:blank",
  title: "Conflict",
  status: 409,
  code: "attempt_not_in_progress",
  detail: `attempt ${ATTEMPT} is completed`,
} as const;

/** The refusal of a candidate's request while the attempt is suspended. */
const SUSPENDED = {
  type: "about:blank",
  title: "Conflict",
  status: 409,
  code: "attempt_suspended",
  detail: `attempt ${ATTEMPT} is suspended`,
} as const;

/** The refusal of every request while the operator suspends the tenant. */
const TENANT_SUSPENDED = {
  type: "about:blank",
  title: "Forbidden",
  status: 403,
  code: "tenant_suspended",
  detail: "the tenant is suspended",
} as const;

/** The refusal of the item while the attempt awaits a stage. */
const AWAITING_STAGE = {
  type: "about:blank",
  title: "Conflict",
  status: 409,
  code: "awaiting_stage",
  detail: `attempt ${ATTEMPT} awaits the next stage of an adaptive section`,
} as const;

/** The refusal of the item while the attempt awaits a test part's opening. */
const AWAITING_OPENING = {
  type: "about:blank",
  title: "Conflict",
  status: 409,
  code: "awaiting_opening",
  detail: `attempt ${ATTEMPT} awaits the opening of a test part`,
} as const;

/**
 * The refusal of a change to an item the candidate has left, or whose time
 * limit has elapsed.
 */
export const ITEM_NOT_OPEN = {
  type: "about:blank",
  title: "Conflict",
  status: 409,
  code: "item_not_open",
  detail: "the time limit of section S1 has elapsed",
} as const;

/** The refusal of a response longer than its interaction takes. */
const TOO_LONG = {
  type: "about:blank",
  title: "Unprocessable Content",
  status: 422,
  code: "invalid_response",
  detail: "the response is longer than its interaction takes",
} as const;

/** The refusal of a review of an attempt in progress. */
const NOT_COMPLETED = {
  type: "about:blank",
  title: "Conflict",
  status: 409,
  code: "attempt_not_completed",
  detail: `attempt ${ATTEMPT} is in progress`,
} as const;

/** The refusal of a file the attempt does not hold. */
const NO_FILE = {
  type: "about:blank",
  title: "Not Found",
  status: 404,
  code: "not_found",
  detail: `attempt ${ATTEMPT} holds no such file`,
} as const;

/** The candidate file the stand-in keeps for an upload. */
export const FILE = "fil_01m92qm4c5f3nsz7q8vbe7x2kd" as FileId;

/** The answer to a request the kernel fails. */
const INTERNAL_ERROR = {
  type: "about:blank",
  title: "Internal Server Error",
  status: 500,
  code: "internal_error",
  detail: "the kernel failed",
} as const;

/** The response the stand-in's items declare unless given others. */
export const RESPONSE = "RESPONSE" as ResponseId;

/** The path of the item changes the stand-in answers, by item and kind. */
const ITEM_CHANGE = /^\/v1\/attempts\/[^/]+\/items\/([^/]+)\/([a-z]+)$/;

/**
 * A change to an item the stand-in received: a save, upload, play, or
 * comment.
 */
interface ReceivedChange {
  readonly save: string;
  readonly revision: number;
}

/** A save request the stand-in received. */
interface ReceivedSave extends ReceivedChange {
  readonly responses: Readonly<Record<ResponseId, QtiValue>>;
  readonly states?: Readonly<Record<ResponseId, string>>;
}

/** An upload the stand-in received. */
interface ReceivedUpload extends ReceivedChange {
  readonly response: ResponseId;
  readonly name: string | null;
  readonly state: string | null;
  /** The media type the request declares. */
  readonly type: string | null;
  readonly file: Blob;
}

/** A play the stand-in received. */
interface ReceivedPlay extends ReceivedChange {
  readonly response: ResponseId;
}

/** A comment request the stand-in received. */
interface ReceivedComment extends ReceivedChange {
  readonly comment: string;
}

/** What the stand-in keeps of an item. */
interface KeptItem {
  revision: number;
  /** The identifiers of the changes applied. */
  readonly saves: Set<string>;
  readonly responses: Record<ResponseId, QtiValue>;
  /** The states of portable custom interactions, by response. */
  readonly states: Record<ResponseId, string>;
  /** The candidate's comment, once one is saved. */
  comment?: string;
  /** Whether its time has ended. */
  isClosed: boolean;
}

/** Responses the stand-in recorded for an item, in one change. */
interface Applied {
  readonly item: ItemKey;
  readonly responses: Readonly<Record<ResponseId, QtiValue>>;
}

/** What an answer of another device names beside its value. */
interface AnsweredElsewhere {
  readonly response?: ResponseId;
  readonly state?: string | undefined;
}

/** The value the JSON body of the request `init` describes holds. */
function jsonBody(init: RequestInit | undefined): unknown {
  if (typeof init?.body !== "string") {
    throw new TypeError("the request's body is JSON text");
  }
  return JSON.parse(init.body);
}

/** The signal of the request `init` describes, if it has one. */
function signalOf(init: RequestInit | undefined): AbortSignal | undefined {
  return init?.signal ?? undefined;
}

/** `problem` as the answer to a request the kernel refuses or fails. */
function problemResponse(problem: Problem): Response {
  return jsonResponse(problem, problem.status, "application/problem+json");
}

/**
 * The stand-in: its `fetch` answers the client's requests, and its fields
 * script how it answers and record what reached it.
 */
export class ScriptedKernel {
  /** Every save request that reached the stand-in, in order. */
  readonly received: ReceivedSave[] = [];
  /** What the saves applied recorded, in order, those from elsewhere too. */
  readonly applied: Applied[] = [];
  /** Every upload that reached the stand-in, in order. */
  readonly uploads: ReceivedUpload[] = [];
  /** The item each move that reached the stand-in was made from, in order. */
  readonly movedFrom: ItemKey[] = [];
  /** The identifiers of the submissions made. */
  readonly submissions = new Set<SaveId>();
  /** The identifiers of the moves made. */
  readonly moves = new Set<SaveId>();
  /** The identifier of each move asked for, in order. */
  readonly movedAs: SaveId[] = [];
  /** Every play that reached the stand-in, in order. */
  readonly plays: ReceivedPlay[] = [];
  /** When each save request reached the stand-in, as `Date.now()` gives it. */
  readonly receivedAt: number[] = [];
  /**
   * When each retrieval of the item reached the stand-in, as `Date.now()`
   * gives it.
   */
  readonly retrievedAt: number[] = [];
  /** Whether requests reach the stand-in; when not, they fail as offline. */
  online = true;
  /**
   * Whether the connection drops after the stand-in applies a change, a
   * move, a submission, or the end, so that the request fails before its
   * acknowledgement arrives.
   */
  dropsAcknowledgments = false;
  /**
   * Whether the stand-in fails retrievals of the item and of the review
   * with status 500.
   */
  failsRetrievals = false;
  /**
   * Whether an item the candidate has left takes changes still, as in a test
   * part navigated in nonlinear mode, or is closed.
   */
  takesItemsLeft = false;
  /** Whether the candidate may open no item again that they have left. */
  closesItemsLeft = false;
  /**
   * What the answers that bring an item, to a retrieval or a move, wait for,
   * each saying where the attempt stood as it was asked for.
   */
  itemsHeld: Promise<void> | undefined;
  /** When the proxy answered each request itself, as `Date.now()` gives it. */
  readonly proxiedAt: number[] = [];
  /** Whether the attempt is completed, so that no item is presented. */
  completed = false;
  /**
   * What a proxy in front of the stand-in answers itself, with an HTML page,
   * or where `isCut` with the beginning of a JSON document: the requests whose
   * path ends in `route`, with `status`, and with `Retry-After` where it is
   * given; none by default.
   */
  proxy:
    | {
        readonly route: string;
        readonly status: number;
        readonly isCut?: boolean;
        readonly retryAfter?: string;
      }
    | undefined;
  /**
   * The requests whose path ends in `route` that the stand-in refuses with
   * 503 `temporarily_unavailable` and `Retry-After: retryAfter`, as the
   * kernel does when it cannot take them for now; none by default.
   */
  unavailable:
    | {
        readonly route: "files" | "responses" | "state";
        readonly retryAfter: string;
      }
    | undefined;
  /** Whether the operator suspends the tenant, which refuses every request. */
  isTenantSuspended = false;
  /** When the stand-in refused each request as unavailable. */
  readonly unavailableAt: number[] = [];
  /**
   * The problem with which the stand-in refuses saves, uploads, plays, and
   * comments, if it does.
   */
  refusal: Problem | undefined;
  /**
   * The problem with which the stand-in refuses waiting requests for the
   * state, if it does.
   */
  waitRefusal: Problem | undefined;
  /**
   * Whether the stand-in answers a waiting request once the seconds it asks
   * for have passed, as the kernel does. The times it then reports are those
   * the test last set.
   */
  endsWaits = false;
  /** How many waiting requests for the state reached the stand-in. */
  waitingRequests = 0;
  /**
   * How many saves, uploads, plays, and comments their sender aborted
   * before the answer.
   */
  abortedChanges = 0;
  /** How many seconds the asset URLs of each item view remain valid. */
  assetValidSeconds = 3600;
  /** The attempt's PNP document, which the candidate session carries. */
  pnpDocument: string | undefined;
  /** The supports the PNP document names, which the session carries. */
  supports: Supports = { active: [], offered: [], prohibited: [] };
  /**
   * The seconds left in each active timed unit, by its identifier, which
   * every answer carries.
   */
  remainingTimes: readonly RemainingTime[] = [];
  /**
   * The seconds until the delivery's end, which every answer about an open
   * attempt carries; none for a delivery without an end.
   */
  untilDeliveryEnd: number | undefined;
  /** Whether that end comes before the attempt's time limits can end it. */
  deliveryEndComesFirst = true;
  /**
   * The seconds left of the breaks the candidate is granted, or `undefined`
   * where they are granted none.
   */
  secondsOfBreaks: number | undefined;
  /** The identifier of each break started, in order. */
  readonly breaks: SaveId[] = [];
  /**
   * The minutes before the end of a time limit at which the delivery warns,
   * which every answer carries.
   */
  timeWarningMinutes = 5;
  /**
   * The scheduled test parts that closed before the attempt started, which
   * every answer carries.
   */
  closedBeforeStart: readonly NamedTestPart[] = [];
  /**
   * The test part whose opening a move then awaits, with the seconds until
   * it opens, as a move that ends a part before the next opens does.
   */
  awaitedAfterMove:
    { readonly part: AwaitedTestPart; readonly seconds: number } | undefined;
  /** The method and path of every request that reached the stand-in. */
  readonly routes: string[] = [];
  /**
   * Whether every response is that of a portable custom interaction, which an
   * item view otherwise names once it has reported a state.
   */
  isPortable = false;
  readonly #items: ReadonlyMap<ItemKey, KeptItem>;
  /** The bytes of each candidate file the stand-in keeps, by identifier. */
  readonly #files = new Map<string, Blob>();
  #version = 1;
  #position = FIRST_ITEM;
  #positionChange: PositionChange = "started";
  #isSuspended = false;
  /** Until when a suspended attempt takes a change, by the device's clock. */
  #takesChangesUntil = 0;
  /** The break the candidate is on. */
  #break: SaveId | undefined;
  #isAwaitingStage = false;
  /**
   * The test part whose opening the attempt awaits, with the seconds until
   * it opens as of the latest answer.
   */
  #awaitedPart:
    { readonly part: AwaitedTestPart; readonly seconds: number } | undefined;
  /** Changes wait for this before they are answered. */
  #gate: Promise<void> = Promise.resolve();
  #releaseGate: (() => void) | undefined;
  /** Those waiting for a number of saves to arrive. */
  readonly #arrivals = new Set<{ count: number; arrived: () => void }>();
  /** Answers the waiting requests for the state that are open. */
  readonly #waiting = new Set<(response: Response) => void>();

  /**
   * A stand-in whose items declare the responses `declared`, each NULL
   * until a change records it.
   */
  constructor(declared: readonly ResponseId[] = [RESPONSE]) {
    this.#items = new Map(
      [FIRST_ITEM, SECOND_ITEM].map((item) => [
        item,
        {
          revision: 0,
          saves: new Set(),
          responses: Object.fromEntries(
            declared.map((identifier) => [identifier, { base: null }]),
          ),
          states: {},
          isClosed: false,
        },
      ]),
    );
  }

  /** Whether it refuses a save of `value`, as one longer than allowed. */
  refuses: (value: QtiValue) => boolean = () => false;

  /** The kernel's `fetch`, which the client sends its requests with. */
  readonly fetch = async (
    input: RequestInfo | URL,
    init?: RequestInit,
  ): Promise<Response> => {
    // A request whose signal has aborted is not sent.
    init?.signal?.throwIfAborted();
    if (!this.online) {
      throw new TypeError("Failed to fetch");
    }
    const url = new URL(input instanceof Request ? input.url : input);
    const route = `${init?.method ?? "GET"} ${url.pathname}`;
    this.routes.push(route);
    if (this.isTenantSuspended) {
      return problemResponse(TENANT_SUSPENDED);
    }
    const { proxy } = this;
    if (proxy !== undefined && url.pathname.endsWith(`/${proxy.route}`)) {
      this.proxiedAt.push(Date.now());
      const [type, body] =
        proxy.isCut === true
          ? ["application/json", '{"attempt":']
          : ["text/html", "<html><body>Not now</body></html>"];
      return new Response(body, {
        status: proxy.status,
        headers: {
          "Content-Type": type,
          ...(proxy.retryAfter === undefined
            ? {}
            : { "Retry-After": proxy.retryAfter }),
        },
      });
    }
    const { unavailable } = this;
    if (
      unavailable !== undefined &&
      url.pathname.endsWith(`/${unavailable.route}`)
    ) {
      this.unavailableAt.push(Date.now());
      const response = problemResponse({
        type: "about:blank",
        title: "Service Unavailable",
        status: 503,
        code: "temporarily_unavailable",
        detail: "the database was unavailable",
      });
      response.headers.set("Retry-After", unavailable.retryAfter);
      return response;
    }
    const change = ITEM_CHANGE.exec(url.pathname);
    if (init?.method === "POST" && change !== null) {
      const [, item = "", kind = ""] = change;
      if (kind === "submission") {
        return this.#submit(item as ItemKey, jsonBody(init) as SubmitItem);
      }
      return this.#changeItem(item as ItemKey, kind, url.searchParams, init);
    }
    switch (route) {
      case "GET /v1/candidate-session":
        return jsonResponse({
          attempt: ATTEMPT,
          supports: this.supports,
          ...(this.pnpDocument === undefined
            ? {}
            : { pnp_document: this.pnpDocument }),
        });
      case `GET /v1/attempts/${ATTEMPT}/state`:
        return url.searchParams.has("wait")
          ? this.#wait(
              Number(url.searchParams.get("seen")),
              Number(url.searchParams.get("wait")),
              signalOf(init),
            )
          : jsonResponse(this.#status());
      case `POST /v1/attempts/${ATTEMPT}/moves`:
        return this.#bring(this.#move(jsonBody(init) as MoveCandidate));
      case `POST /v1/attempts/${ATTEMPT}/break`:
        return this.#takeBreak(jsonBody(init) as TakeBreak);
      case `POST /v1/attempts/${ATTEMPT}/return`:
        return this.#returnFromBreak(jsonBody(init) as ReturnFromBreak);
      case `POST /v1/attempts/${ATTEMPT}/end`:
        return this.#end();
      case `GET /v1/attempts/${ATTEMPT}/item`:
        this.retrievedAt.push(Date.now());
        return this.#bring(this.#item());
      case `GET /v1/attempts/${ATTEMPT}/files/${FILE}`:
        return this.#file();
      case `GET /v1/attempts/${ATTEMPT}/review`:
        return this.#review();
      default:
        return jsonResponse({ status: 404, code: "not_found" }, 404);
    }
  };

  /**
   * Opens the attempt through the stand-in, holding saves in `store`, or in
   * the store of the device when none is given, until `signal` is aborted, after
   * the controller `previous`, if any.
   */
  open(
    store?: SaveStore,
    signal?: AbortSignal,
    previous?: AttemptController,
  ): Promise<AttemptController> {
    return AttemptController.open(
      {
        baseUrl: "https://kernel.example",
        candidateSessionToken: CANDIDATE_SESSION_TOKEN,
        fetch: this.fetch,
      },
      {
        ...(store === undefined ? {} : { store }),
        ...(signal === undefined ? {} : { signal }),
        previous,
      },
    );
  }

  /**
   * Resolves once `count` save requests have reached the stand-in; rejects
   * when they have not within the wait of `@provatia/kernel-testing/waits`.
   */
  receiving(count: number): Promise<void> {
    return eventWithinWait(`save request ${count}`, (occurred) => {
      const arrival = {
        count,
        arrived: () => occurred(undefined),
      };
      this.#arrivals.add(arrival);
      this.#notifyArrivals();
      return () => {
        this.#arrivals.delete(arrival);
      };
    });
  }

  /** Holds the answers to changes until {@link ScriptedKernel.release}. */
  hold(): void {
    this.#gate = new Promise((resolve) => {
      this.#releaseGate = resolve;
    });
  }

  /** Answers the changes held since {@link ScriptedKernel.hold}. */
  release(): void {
    this.#releaseGate?.();
  }

  /** Leaves `times` to the attempt, as a client does that grants time. */
  grant(times: readonly RemainingTime[]): void {
    this.remainingTimes = times;
    this.#advance();
  }

  /**
   * Moves the candidate to `position` for the reason `change`, as another
   * connection's move or the end of a timed unit does: the waiting requests
   * open report the move, and a change to the item left is refused.
   */
  move(position: ItemKey, change: PositionChange): void {
    this.#position = position;
    this.#positionChange = change;
    this.#advance();
  }

  /**
   * Has the time of the item at the candidate's position end, in a part
   * navigated in nonlinear mode: the waiting requests open report the new
   * version, at the same position, and the item is closed.
   */
  closeItem(): void {
    this.#kept(this.#position).isClosed = true;
    this.#advance();
  }

  /**
   * Has the time of the first item end, once, as that of its section does: it
   * is closed, and a candidate who is at it is moved to the second.
   */
  endTime(): void {
    const first = this.#kept(FIRST_ITEM);
    if (this.state === "in_progress" && !first.isClosed) {
      first.isClosed = true;
      if (this.#position === FIRST_ITEM) {
        this.move(SECOND_ITEM, "time_limit_elapsed");
      } else {
        this.#advance();
      }
    }
  }

  /**
   * Records `value` as `response`, with `state` where it is a portable custom
   * interaction's, for the item at the candidate's position, as another
   * device's save does: the item's revision advances, and nothing tells of it.
   */
  answerElsewhere(
    value: QtiValue,
    { response = RESPONSE, state }: AnsweredElsewhere = {},
  ): void {
    if (this.state === "in_progress") {
      const kept = this.#kept(this.#position);
      kept.responses[response] = value;
      if (state !== undefined) {
        kept.states[response] = state;
      }
      kept.revision += 1;
      this.applied.push({
        item: this.#position,
        responses: { [response]: value },
      });
    }
  }

  /**
   * Has a client suspend an open attempt, `secondsAgo`: the waiting requests
   * open report it, and every other request of the candidate is refused until
   * {@link ScriptedKernel.resume}, but for a change to an item within 90 seconds
   * of the suspension. It takes a break of the candidate over.
   */
  suspend(secondsAgo = 0): void {
    if (this.state === "in_progress" || this.isOnBreak) {
      this.#break = undefined;
      this.#isSuspended = true;
      this.#takesChangesUntil = Date.now() + (90 - secondsAgo) * 1000;
      this.#advance();
    }
  }

  /** Has a client, or the limit of a break, resume a suspended attempt. */
  resume(): void {
    if (this.state === "suspended") {
      this.#break = undefined;
      this.#isSuspended = false;
      this.#advance();
    }
  }

  /** Loses the waiting requests open on their way, which get no answer more. */
  loseWaits(): void {
    this.#waiting.clear();
  }

  /** Has a client end the attempt, which the waiting requests open report. */
  terminate(): void {
    if (!this.completed) {
      this.completed = true;
      this.#advance();
    }
  }

  /**
   * Has the attempt await a stage of an adaptive section, as a move past
   * the last item of a stage does: the waiting requests open report it, with
   * no position, and the item is refused until
   * {@link ScriptedKernel.presentStage}.
   */
  awaitStage(): void {
    this.#isAwaitingStage = true;
    this.#advance();
  }

  /**
   * Has the stage awaited arrive, which moves the candidate to its first
   * item, `position`.
   */
  presentStage(position: ItemKey): void {
    this.#isAwaitingStage = false;
    this.#position = position;
    this.#positionChange = "moved";
    this.#advance();
  }

  /**
   * Has the attempt await the opening of `part` in `seconds`, as an attempt
   * started before it, or that ended the part before it, does: the waiting
   * requests open report it, with no position, and the item is refused
   * until {@link ScriptedKernel.openTestPart}.
   */
  awaitTestPart(part: AwaitedTestPart, seconds: number): void {
    this.#awaitedPart = { part, seconds };
    this.#advance();
  }

  /**
   * Opens the test part awaited, which moves the candidate to its first
   * item, `position`.
   */
  openTestPart(position: ItemKey): void {
    this.#awaitedPart = undefined;
    this.#position = position;
    this.#positionChange = "test_part_opened";
    this.#advance();
  }

  /**
   * Has another connection move the candidate to another item and then end
   * the attempt: the waiting requests open report the move, the next one the
   * end, and the item is refused from then on.
   */
  endElsewhere(): void {
    this.move(SECOND_ITEM, "moved");
    this.terminate();
  }

  /**
   * Puts the attempt back as it was at its start, as from a backup, with its
   * version moved on beyond any it told of: the waiting requests open report
   * that.
   */
  goBack(): void {
    for (const kept of this.#items.values()) {
      kept.revision = 0;
      for (const response of Object.keys(kept.responses) as ResponseId[]) {
        kept.responses[response] = { base: null };
      }
    }
    this.#version += 1_000_000;
    this.move(FIRST_ITEM, "started");
  }

  /** The responses the stand-in recorded for the first item. */
  get recorded(): Record<ResponseId, QtiValue> {
    return { ...this.#kept(FIRST_ITEM).responses };
  }

  /** Where the attempt stands. */
  get state(): AttemptState {
    if (this.completed) {
      return "completed";
    }
    return this.#isSuspended ? "suspended" : "in_progress";
  }

  /** Whether `item` takes no answer any more. */
  isClosed(item: ItemKey): boolean {
    return this.completed || this.#kept(item).isClosed;
  }

  /** Whether the candidate is on a break. */
  get isOnBreak(): boolean {
    return this.#break !== undefined && !this.completed;
  }

  #kept(item: ItemKey): KeptItem {
    const kept = this.#items.get(item);
    if (kept === undefined) {
      throw new Error(`the attempt has no item ${item}`);
    }
    return kept;
  }

  /**
   * Resolves the waits of {@link ScriptedKernel.receiving} that enough saves
   * have reached.
   */
  #notifyArrivals(): void {
    for (const arrival of this.#arrivals) {
      if (this.received.length >= arrival.count) {
        arrival.arrived();
      }
    }
  }

  /**
   * Advances the attempt's version, and answers the waiting requests open
   * with the state.
   */
  #advance(): void {
    this.#version += 1;
    const status = jsonResponse(this.#status());
    for (const answer of this.#waiting) {
      answer(status.clone());
    }
  }

  /** The attempt's status, which every answer carries. */
  #status() {
    return {
      attempt: ATTEMPT,
      state: this.state,
      version: this.#version,
      ...(this.completed ||
      this.#isAwaitingStage ||
      this.#awaitedPart !== undefined
        ? {}
        : { position: this.#position }),
      position_change: this.completed ? "ended" : this.#positionChange,
      awaiting_stage: this.#isAwaitingStage,
      ...(this.#awaitedPart === undefined
        ? {}
        : {
            awaiting_test_part: this.#awaitedPart.part,
            seconds_until_opening: this.#awaitedPart.seconds,
          }),
      ...(this.closedBeforeStart.length === 0
        ? {}
        : { test_parts_closed_before_start: this.closedBeforeStart }),
      remaining_times: this.remainingTimes.map((unit) => ({
        ...unit,
        running: this.state === "in_progress" && !this.#isAwaitingStage,
      })),
      time_warning_minutes: this.timeWarningMinutes,
      ...(this.completed || this.untilDeliveryEnd === undefined
        ? {}
        : {
            seconds_until_delivery_end: this.untilDeliveryEnd,
            delivery_end_comes_first: this.deliveryEndComesFirst,
          }),
      ...(this.completed || this.secondsOfBreaks === undefined
        ? {}
        : {
            breaks: {
              seconds_left: this.secondsOfBreaks,
              ...(this.#break === undefined ? {} : { current: this.#break }),
            },
          }),
    };
  }

  /**
   * The answer to a request for a break: the attempt as it stands for one
   * made before or sent during a break, and otherwise on the break.
   */
  #takeBreak({ save }: TakeBreak): Response {
    if (this.#break === undefined && !this.breaks.includes(save)) {
      if (this.#halt !== undefined) {
        return problemResponse(this.#halt);
      }
      if (this.secondsOfBreaks === 0) {
        return problemResponse({
          type: "about:blank",
          title: "Conflict",
          status: 409,
          code: "breaks_used_up",
          detail: "the breaks have taken the time the delivery allows",
        });
      }
      this.breaks.push(save);
      this.#break = save;
      this.#isSuspended = true;
      this.#takesChangesUntil = 0;
      this.#advance();
    }
    return this.#acknowledge(jsonResponse(this.#status()));
  }

  /** The answer to a return from the break `ended`. */
  #returnFromBreak({ break: ended }: ReturnFromBreak): Response {
    if (this.#break === ended) {
      this.resume();
    } else if (this.#halt !== undefined && !this.isOnBreak) {
      return problemResponse(this.#halt);
    }
    return this.#acknowledge(jsonResponse(this.#status()));
  }

  /** The refusal of a request that needs the attempt in progress. */
  get #halt(): Problem | undefined {
    if (this.completed) {
      return NOT_IN_PROGRESS;
    }
    return this.#isSuspended ? SUSPENDED : undefined;
  }

  /** The refusal of a request that needs it to stand at an item, too. */
  get #notAtItem(): Problem | undefined {
    const awaiting = this.#isAwaitingStage ? AWAITING_STAGE : AWAITING_OPENING;
    return (
      this.#halt ??
      (this.#isAwaitingStage || this.#awaitedPart !== undefined
        ? awaiting
        : undefined)
    );
  }

  /**
   * The answer to a retrieval of the item: refused where the attempt shows
   * none, failed while {@link ScriptedKernel.failsRetrievals}, and otherwise
   * the item view.
   */
  #item(): Response {
    const problem =
      this.#notAtItem ?? (this.failsRetrievals ? INTERNAL_ERROR : undefined);
    return problem === undefined
      ? jsonResponse(this.#view())
      : problemResponse(problem);
  }

  /** `answer`, once {@link ScriptedKernel.itemsHeld} lets it go. */
  async #bring(answer: Response): Promise<Response> {
    await this.itemsHeld;
    return answer;
  }

  /** `answer`, unless the connection drops before it arrives. */
  #acknowledge(answer: Response): Response {
    if (this.dropsAcknowledgments) {
      throw new TypeError("Failed to fetch");
    }
    return answer;
  }

  /**
   * The answer to a move from `from`: the view of the item it leads to, the
   * state awaiting {@link ScriptedKernel.awaitedAfterMove}, or a refusal where
   * no item is open or from another position than the candidate's. One made
   * before is not made again.
   */
  #move({ save, from, ...asked }: MoveCandidate): Response {
    const isMade = this.moves.has(save);
    this.movedAs.push(save);
    this.movedFrom.push(from);
    const problem = this.#notAtItem;
    if (problem !== undefined) {
      return problemResponse(problem);
    }
    if (!isMade) {
      if (from !== this.#position) {
        return problemResponse({
          type: "about:blank",
          title: "Conflict",
          status: 409,
          code: "stale_position",
          detail: `the candidate is at ${this.#position}`,
        });
      }
      const awaited = this.awaitedAfterMove;
      if (awaited !== undefined) {
        this.moves.add(save);
        this.awaitTestPart(awaited.part, awaited.seconds);
        return this.#acknowledge(jsonResponse(this.#status()));
      }
      const to = asked.move === "previous" ? FIRST_ITEM : SECOND_ITEM;
      if (to === from || this.#kept(to).isClosed) {
        return problemResponse({
          type: "about:blank",
          title: "Conflict",
          status: 409,
          code: "move_not_available",
          detail: `no move leads from ${from} to ${to}`,
        });
      }
      this.moves.add(save);
      this.move(to, "moved");
    }
    return this.#acknowledge(jsonResponse(this.#view()));
  }

  /**
   * The answer to a submission of `item` stating `revision`, which advances
   * the item session's, or a refusal as of a change; one made before is not
   * made again.
   */
  #submit(item: ItemKey, { save, revision }: SubmitItem): Response {
    if (!this.submissions.has(save)) {
      const problem = this.#halt ?? this.#refusal(item, revision);
      if (problem !== undefined) {
        return problemResponse(problem);
      }
      this.#kept(item).revision += 1;
      this.submissions.add(save);
    }
    return this.#acknowledge(
      jsonResponse({ ...this.#status(), revision: this.#kept(item).revision }),
    );
  }

  /**
   * The refusal of a change to `item` that states `revision`, in the kernel's
   * order: where the revision is another than the item's, or the item is open
   * no more.
   */
  #refusal(item: ItemKey, revision: number): Problem | undefined {
    const kept = this.#kept(item);
    if (revision !== kept.revision) {
      return {
        type: "about:blank",
        title: "Conflict",
        status: 409,
        code: "stale_revision",
        detail: `the revision is ${kept.revision}`,
        current_revision: kept.revision,
      };
    }
    return kept.isClosed || (item !== this.#position && !this.takesItemsLeft)
      ? ITEM_NOT_OPEN
      : undefined;
  }

  /** The answer to the end of the attempt, refused once it has ended. */
  #end(): Response {
    if (this.#halt !== undefined) {
      return problemResponse(this.#halt);
    }
    this.terminate();
    return this.#acknowledge(jsonResponse(this.#status()));
  }

  /**
   * The view of the item at the candidate's position, whose image is under
   * a grant numbered by the retrieval that issued it.
   */
  #view() {
    const { revision, responses, states, comment, isClosed } = this.#kept(
      this.#position,
    );
    const interactions = this.isPortable
      ? Object.keys(responses)
      : Object.keys(states);
    return {
      ...this.#status(),
      item: this.#position,
      number: this.#position === FIRST_ITEM ? 1 : 2,
      test_part_last_number: 2,
      markup: `<qti-assessment-item><qti-item-body><img src="/v1/assets/grant-${this.retrievedAt.length}/ast_06hzp1s9q4d4m8qz7v3d5r8tvx" alt=""/></qti-item-body></qti-assessment-item>`,
      stimuli: [],
      rubric_blocks: [],
      revision,
      responses: { ...responses },
      portable_custom_interactions: interactions.map((identifier) => ({
        response_identifier: identifier,
        properties: {},
        template_variables: {},
        context_variables: {},
        modules: {},
        state: states[identifier as ResponseId],
      })),
      moves: movesFrom(
        this.#position,
        this.closesItemsLeft
          ? []
          : [FIRST_ITEM, SECOND_ITEM].filter(
              (item) => !this.#kept(item).isClosed,
            ),
      ),
      item_state: isClosed ? "closed" : "interacting",
      comments_allowed: true,
      ...(comment === undefined ? {} : { comment }),
      asset_urls_valid_seconds: this.assetValidSeconds,
    };
  }

  /** The answer to a download of the candidate file the stand-in keeps. */
  #file(): Response {
    const file = this.#files.get(FILE);
    if (this.#isSuspended) {
      return problemResponse(SUSPENDED);
    }
    return file === undefined
      ? problemResponse(NO_FILE)
      : new Response(file, { headers: { "Content-Type": file.type } });
  }

  /**
   * The answer to a retrieval of the review: refused while the attempt is
   * in progress, failed while {@link ScriptedKernel.failsRetrievals}, and
   * otherwise the first item with its responses, under the review policy
   * `responses`.
   */
  #review(): Response {
    if (!this.completed) {
      return problemResponse(NOT_COMPLETED);
    }
    if (this.failsRetrievals) {
      return problemResponse(INTERNAL_ERROR);
    }
    return jsonResponse({
      ...this.#status(),
      result_status: "final",
      review_policy: "responses",
      test_feedback: [],
      items: [
        {
          item: FIRST_ITEM,
          number: 1,
          markup: "<qti-assessment-item/>",
          stimuli: [],
          responses: this.recorded,
          portable_custom_interactions: [],
        },
      ],
      not_presented: [],
      not_reviewable: [],
      asset_urls_valid_seconds: this.assetValidSeconds,
    });
  }

  /**
   * A waiting request for the state, stating the version `seen`: it is
   * refused with {@link ScriptedKernel.waitRefusal}, reports the state at
   * once if its version is not `seen`, and otherwise once the version
   * advances, or `seconds` have passed where {@link ScriptedKernel.endsWaits},
   * unless it is aborted.
   */
  #wait(
    seen: number,
    seconds: number,
    signal: AbortSignal | undefined,
  ): Promise<Response> {
    this.waitingRequests += 1;
    if (this.waitRefusal !== undefined) {
      return Promise.resolve(problemResponse(this.waitRefusal));
    }
    if (seen !== this.#version) {
      return Promise.resolve(jsonResponse(this.#status()));
    }
    return new Promise((resolve, reject) => {
      const answer = (response: Response) => {
        this.#waiting.delete(answer);
        resolve(response);
      };
      this.#waiting.add(answer);
      if (this.endsWaits) {
        setTimeout(() => answer(jsonResponse(this.#status())), seconds * 1000);
      }
      signal?.addEventListener("abort", () => {
        this.#waiting.delete(answer);
        reject(new DOMException("the request was aborted", "AbortError"));
      });
    });
  }

  /**
   * The change of the kind `kind`, `responses`, `files`, `plays`, or
   * `comment`, to the item `item`, which the request `init` makes.
   */
  #changeItem(
    item: ItemKey,
    kind: string,
    query: URLSearchParams,
    init: RequestInit,
  ): Promise<Response> {
    const signal = signalOf(init);
    switch (kind) {
      case "responses":
        return this.#save(item, jsonBody(init) as ReceivedSave, signal);
      case "files":
        return this.#upload(item, query, init, signal);
      case "plays":
        return this.#play(item, jsonBody(init) as ReceivedPlay, signal);
      case "comment":
        return this.#saveComment(
          item,
          jsonBody(init) as ReceivedComment,
          signal,
        );
      default:
        return Promise.resolve(
          jsonResponse({ status: 404, code: "not_found" }, 404),
        );
    }
  }

  #save(
    item: ItemKey,
    request: ReceivedSave,
    signal: AbortSignal | undefined,
  ): Promise<Response> {
    this.received.push(request);
    this.receivedAt.push(Date.now());
    this.#notifyArrivals();
    return this.#change(item, request, signal, ({ responses, states }) => {
      Object.assign(responses, request.responses);
      Object.assign(states, request.states);
      this.applied.push({ item, responses: request.responses });
    });
  }

  /**
   * An upload, whose query names the response, the save identifier, the
   * revision, and the file's name, and whose body is the file.
   */
  #upload(
    item: ItemKey,
    query: URLSearchParams,
    init: RequestInit,
    signal: AbortSignal | undefined,
  ): Promise<Response> {
    if (!(init.body instanceof Blob)) {
      throw new TypeError("an upload's body is a file");
    }
    const upload: ReceivedUpload = {
      save: query.get("save") ?? "",
      revision: Number(query.get("revision")),
      response: query.get("response") as ResponseId,
      name: query.get("name"),
      state: query.get("state"),
      type: new Headers(init.headers).get("Content-Type"),
      file: init.body,
    };
    this.uploads.push(upload);
    return this.#change(item, upload, signal, ({ responses }) => {
      this.#files.set(FILE, upload.file);
      responses[upload.response] = {
        base: {
          file: {
            mime: upload.type,
            ...(upload.name === null ? {} : { name: upload.name }),
            id: FILE,
          },
        },
      };
    });
  }

  /** A play, which counts one more play in the response it names. */
  #play(
    item: ItemKey,
    request: ReceivedPlay,
    signal: AbortSignal | undefined,
  ): Promise<Response> {
    this.plays.push(request);
    return this.#change(item, request, signal, ({ responses }) => {
      const counted = responses[request.response];
      const plays =
        counted !== undefined && "base" in counted
          ? Number(counted.base?.["integer"] ?? 0)
          : 0;
      responses[request.response] = { base: { integer: plays + 1 } };
    });
  }

  #saveComment(
    item: ItemKey,
    request: ReceivedComment,
    signal: AbortSignal | undefined,
  ): Promise<Response> {
    return this.#change(item, request, signal, (kept) => {
      kept.comment = request.comment;
    });
  }

  /**
   * Answers the change `request` to the item `item` once the changes held
   * are released: applied by `apply` to what is kept of the item, unless it
   * repeats a save identifier applied before or is refused, by
   * {@link ScriptedKernel.refusal} too, and acknowledged unless the connection
   * drops first.
   */
  async #change(
    item: ItemKey,
    request: ReceivedChange,
    signal: AbortSignal | undefined,
    apply: (kept: KeptItem) => void,
  ): Promise<Response> {
    await new Promise<void>((resolve, reject) => {
      const aborted = () => {
        this.abortedChanges += 1;
        reject(new DOMException("the request was aborted", "AbortError"));
      };
      signal?.addEventListener("abort", aborted, { once: true });
      // The gate is only ever resolved.
      void this.#gate.then(() => {
        signal?.removeEventListener("abort", aborted);
        resolve();
      });
    });
    // The kernel looks at the session before the attempt.
    if (this.refusal?.status === 401) {
      return problemResponse(this.refusal);
    }
    const kept = this.#kept(item);
    if (!kept.saves.has(request.save)) {
      const isGivenBefore =
        this.state === "suspended" && Date.now() <= this.#takesChangesUntil;
      const problem =
        (isGivenBefore ? undefined : this.#halt) ??
        this.#refusal(item, request.revision) ??
        this.refusal;
      if (problem !== undefined) {
        return problemResponse(problem);
      }
      const { responses = {} } = request as Partial<ReceivedSave>;
      if (Object.values(responses).some((value) => this.refuses(value))) {
        return problemResponse(TOO_LONG);
      }
      apply(kept);
      kept.revision += 1;
      kept.saves.add(request.save);
    }
    if (!this.online || this.dropsAcknowledgments) {
      // The change is applied, and the connection drops before the
      // acknowledgement arrives.
      throw new TypeError("Failed to fetch");
    }
    return jsonResponse({
      ...this.#status(),
      item,
      revision: kept.revision,
      responses: { ...kept.responses },
      ...(kept.comment === undefined ? {} : { comment: kept.comment }),
    });
  }
}

/** The time left in the section `S1`, "Warm-up", in seconds. */
export function warmUp(seconds: number): RemainingTime[] {
  return [
    {
      unit: "section",
      identifier: "S1",
      title: "Warm-up",
      seconds,
      running: true,
    },
  ];
}

/** `times`, standing still. */
export function still(times: readonly RemainingTime[]): RemainingTime[] {
  return times.map((unit) => ({ ...unit, running: false }));
}

/** How many retrievals of the item reached `kernel`. */
export function itemRetrievals(kernel: ScriptedKernel): number {
  return kernel.routes.filter((route) => route.endsWith("/item")).length;
}

/** How many requests for the state reached `kernel`, by whether they wait. */
export function stateRequests(kernel: ScriptedKernel) {
  const { routes, waitingRequests: waiting } = kernel;
  const all = routes.filter((route) => route.endsWith("/state")).length;
  return { atOnce: all - waiting, waiting };
}
