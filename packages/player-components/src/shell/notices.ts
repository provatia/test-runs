import type {
  Refusal,
  RemainingTime,
  Snapshot,
} from "@provatia/attempt-controller";
import type { ItemKey } from "@provatia/kernel-client";
import { NOTICE } from "@provatia/tokens/parts/notice";
import { css, html, type PropertyValues } from "lit";
import { repeat } from "lit/directives/repeat.js";

import { heldFor } from "../content/response-values.js";
import { numbersOf, questionsOf } from "./questions.js";
import { TEXT_STYLES } from "./text-styles.js";
import {
  deliveryEndAhead,
  duration,
  isDeliveryEndNear,
  isWithinWarning,
  type Limit,
  limitsShown,
  MINUTE_SECONDS,
  type Place,
  placeName,
  type UnitPlace,
  unitPlace,
} from "./time-left.js";
import { UNLOADED_MILLISECONDS } from "./waits.js";
import { LocalizedElement } from "../localized-element.js";

/**
 * How long the connection is gone, or what the candidate asked for takes,
 * before they are told: most of it is over before they could do anything.
 */
const TOLD_MILLISECONDS = 3_000;

/**
 * How long what is on its way as a pause begins has to arrive, before the
 * candidate is told that it is not saved. Chosen: most of it is saved sooner,
 * and the notice of the pause then says at once that the answers are kept.
 */
const UNSENT_MILLISECONDS = 1_000;

/**
 * How long the candidate is told that the connection is back, or a pause over.
 * Chosen: time to read one sentence unhurried, after which the save indicator
 * still says whether the answers are saved, and the clock that the time runs.
 */
const PASSED_MILLISECONDS = 6_000;

/**
 * How long after the seconds of a minimum time the candidate is told that it
 * has passed: the clock of the device may run ahead of the kernel's, which
 * would refuse them again.
 */
const SPARE_SECONDS = 1;

/**
 * What the kernel refused because a minimum time has not passed: the end of
 * the test, that of a test part that another follows, or a move from the
 * question on screen; and the seconds until it has.
 */
export interface MinimumTimeHold {
  readonly holds: "test_end" | "test_part_end" | "move";
  readonly seconds: number;
}

/**
 * What keeps the candidate from what they asked for last: an `answer` that the
 * item on screen waits for, a `pause` of the test that came first, or a minimum
 * time.
 */
export type Held = "answer" | "pause" | MinimumTimeHold;

/** What a notice says, and whether it is of something that went wrong. */
interface Notice {
  readonly key: string;
  readonly text: string;
  readonly isError?: boolean;
}

/**
 * The least a time left differs from what it would have come to by passing
 * for the candidate to be told: more than the network adds to an answer of the
 * kernel, and less than anybody grants.
 */
const CHANGED_SECONDS = 30;

/**
 * The minutes until the delivery's end, `seconds` away, that a pause says:
 * above an hour in whole hours, above 10 minutes by five, and then each, since
 * it is announced as often as it changes. Chosen, not measured.
 */
function minutesToClose(seconds: number): number {
  const minutes = Math.ceil(seconds / MINUTE_SECONDS);
  const step = minutes > 60 ? 60 : minutes > 10 ? 5 : 1;
  return minutes - (minutes % step);
}

/** The minutes from which on the seconds of a time that changed are left out. */
const ROUNDED_MINUTES = 10;

/** A time left that is told, and by how much it had changed, if it had. */
export interface ToldLimit extends Limit {
  readonly change?: number;
}

/**
 * The milliseconds by the two clocks of the device: one that most systems stop
 * while the device sleeps, and one that somebody may set.
 */
function clocks(): readonly number[] {
  return [performance.now(), Date.now()];
}

/**
 * The times left of `snapshot` once `seconds` have passed, the time until the
 * delivery's end among them whether or not it is shown.
 */
function limitsAfter(
  { timers, untilDeliveryEnd }: Snapshot,
  seconds: number,
): readonly Limit[] {
  return limitsShown(
    timers.map((timer) =>
      timer.running ? { ...timer, seconds: timer.seconds - seconds } : timer,
    ),
    untilDeliveryEnd === undefined ? undefined : untilDeliveryEnd - seconds,
  );
}

/**
 * The units whose time the kernel ended between `previous` and `next`:
 * those whose timers `next` no longer holds once the end of a timed unit has
 * moved the candidate.
 */
function elapsedUnits(
  previous: Snapshot | undefined,
  next: Snapshot,
): readonly RemainingTime[] {
  return next.positionChange === "time_limit_elapsed" &&
    next.state !== "completed"
    ? (previous?.timers ?? []).filter(
        ({ identifier }) =>
          !next.timers.some((left) => left.identifier === identifier),
      )
    : [];
}

/**
 * The units whose end closed the question on screen, at which the kernel
 * leaves the candidate in a part navigated in nonlinear mode.
 */
function closingUnits({ item, timers }: Snapshot): readonly RemainingTime[] {
  return item?.item_state === "closed"
    ? timers.filter(({ seconds }) => seconds === 0)
    : [];
}

/**
 * Whether the time of a unit is up by the page's clock. The kernel ends it by
 * its own, and takes nothing later.
 */
function isTimeUp({ timers, untilDeliveryEnd }: Snapshot): boolean {
  return untilDeliveryEnd === 0 || timers.some(({ seconds }) => seconds === 0);
}

/** A comment that was not saved. */
export interface LostComment {
  readonly item: ItemKey;
  /** Whether the kernel keeps one written elsewhere since in its place. */
  readonly isElsewhere: boolean;
}

/**
 * What the candidate has to know besides the question, each in a notice that
 * needs no dismissal, as the attempt controller's snapshots show it:
 *
 * - that the connection is gone, once it has been for 3 seconds, what becomes
 *   of their answers and of what they asked for, or that the time is up
 *   without it, and that it is back;
 * - that the test is too busy to take a request, or the service behind it is
 *   suspended, for as long as either lasts;
 * - that what they asked for goes on by itself, once it has taken 3 seconds,
 *   and to load the page again where a page of the player has not loaded
 *   within 30;
 * - that the minutes the delivery warns at are left of the test or of a part
 *   of it, for one minute, and that the time of a part was up, until the next
 *   move, or while a question that it closed is on screen;
 * - that they have more time or less than they had, as staff gave them some or
 *   moved the end, for one minute;
 * - that they cannot come back to a question, where the host says so;
 * - which answer the kernel did not take, by the number of its question, and
 *   why, until it is given again or the candidate moves on, and that the one
 *   on screen breaks a constraint of its question;
 * - on which questions left an answer was not given to the kernel, or their
 *   comment not taken by it, as the host says;
 * - that an answer must be given before going on, to which questions one must
 *   be given again, when what a minimum time holds back is allowed, and once it
 *   is, and that the attempt is suspended, with the time until the test closes
 *   for everyone, which goes on, and for 6 seconds that it no longer is.
 *
 * The screen of a break says that the attempt stands still for it, and whether
 * the connection is gone meanwhile.
 *
 * Assistive technology announces each as it appears, and no other with it; one
 * that appears while a recording plays or is made, once that is over.
 *
 * @example
 * ```ts
 * import { loadLocale } from "@provatia/player-components";
 * import type { AttemptController } from "@provatia/attempt-controller";
 *
 * declare const controller: AttemptController;
 *
 * const notices = document.createElement("provatia-notices");
 * notices.locale = await loadLocale(["en"]);
 * controller.subscribe((snapshot) => {
 *   notices.snapshot = snapshot;
 * });
 * document.body.append(notices);
 * ```
 */
export class ProvatiaNotices extends LocalizedElement {
  static override properties = {
    snapshot: { attribute: false },
    isAway: { attribute: false },
    asked: { attribute: false },
    held: { attribute: false },
    oneWay: { attribute: false },
    lostAnswers: { attribute: false },
    lostComments: { attribute: false },
    comments: { attribute: false },
  };

  static override styles = [
    TEXT_STYLES,
    NOTICE,
    css`
      :host {
        font-size: var(--provatia-semantic-font-size-body);
      }
      [part="notices"] {
        display: grid;
        gap: var(--provatia-semantic-space-gap-small);
      }
      [part="notices"]:has(p) {
        padding-block-end: var(--provatia-semantic-space-gap-small);
      }
      /* Where the room for them ends above the moves, the one that matters
         most is the last to be cut. */
      :host([data-scrolls]) [part="notices"] {
        display: flex;
        flex-direction: column-reverse;
      }
    `,
  ];

  /** The attempt as it stands. */
  declare snapshot: Snapshot | undefined;

  /**
   * Whether the candidate has not come back from a break, which its screen
   * tells of.
   */
  declare isAway: boolean;

  /**
   * What the candidate asked for that has not come yet, if anything: a move or
   * the end, which the kernel answers, or the page before either, which loads.
   */
  declare asked: "move" | "end" | "check" | "submission" | undefined;

  /** What keeps the candidate from what they asked for last, if anything. */
  declare held: Held | undefined;

  /**
   * Whether the candidate is told that they cannot come back to a question,
   * as at the start of a part navigated in linear mode.
   */
  declare oneWay: boolean;

  /** The items left with an answer that was not given to the kernel. */
  declare lostAnswers: readonly ItemKey[];

  /** The comments that were not saved, but for one that its field tells of. */
  declare lostComments: readonly LostComment[];

  /**
   * Whether anything the snapshot does not know of is on its way to the kernel,
   * as a comment, or was not saved.
   */
  declare comments: "saving" | "unsaved" | undefined;

  /**
   * Has the notices heard where their status does not reach, and not over a
   * recording, once the code has loaded that does so.
   */
  declare makeHeard: (() => void) | undefined;

  /** The times left that are told, as they were when they were first told. */
  timesLeft: readonly ToldLimit[] = [];

  /** The number or the title of each item the candidate could open, by its key. */
  readonly #places = new Map<ItemKey, Place>();
  /** The answers the kernel did not take, of which the candidate is told. */
  #refusals: readonly Refusal[] = [];
  /** The parts whose time was up at the last move, or closed the question. */
  #elapsed: readonly UnitPlace[] = [];
  /** When the times left were last seen, by each of the {@link clocks}. */
  #seenAt = clocks();
  /**
   * Whether the candidate is told that the connection is gone, or is back. Of
   * one that has returned nothing is told until every answer and comment is
   * saved, which takes as long as a pause does.
   */
  #connection: "offline" | "returned" | "online" | undefined;
  /**
   * Waits before the candidate is told that the connection is gone, or no
   * longer that it is back.
   */
  #connectionTimer: ReturnType<typeof setTimeout> | undefined;
  /**
   * Whether the kernel lacks an answer or a comment during a pause: `awaited`
   * as it is on its way, and `told` once the candidate is told so.
   */
  #unsent: "awaited" | "told" | undefined;
  /** Waits before they are. */
  #unsentTimer: ReturnType<typeof setTimeout> | undefined;
  /** Whether the candidate is told that a pause is over. */
  #isResumed = false;
  /** Waits before they no longer are. */
  #resumedTimer: ReturnType<typeof setTimeout> | undefined;
  /** What is told of the time that what the candidate asked for has taken. */
  #late: "slow" | "unloaded" | undefined;
  /** Waits before the candidate is told that it has. */
  #slowTimer: ReturnType<typeof setTimeout> | undefined;
  /** Whether the minimum time of the hold has passed. */
  #isAllowed = false;
  /** Waits until it has. */
  #minimumTimer: ReturnType<typeof setTimeout> | undefined;

  constructor() {
    super();
    this.snapshot = undefined;
    this.isAway = false;
    this.asked = undefined;
    this.held = undefined;
    this.oneWay = false;
    this.lostAnswers = [];
    this.lostComments = [];
    this.comments = undefined;
  }

  /** The number or the title of `item`, where the candidate could open it. */
  placeOf(item: ItemKey): Place | undefined {
    return this.#places.get(item);
  }

  /** What a notice says of a time left. */
  textOf({ place, seconds, change }: ToldLimit): string {
    const { language, strings } = this.locale;
    const { notices } = strings;
    const whole = Math.ceil(seconds);
    const minutes = Math.floor(whole / MINUTE_SECONDS);
    const isRounded = change !== undefined && minutes >= ROUNDED_MINUTES;
    const time = duration(
      language,
      minutes,
      isRounded ? 0 : whole % MINUTE_SECONDS,
    );
    const text =
      place === undefined
        ? notices.timeLeft(time)
        : notices.timeLeftFor(time, this.#named(place));
    return change === undefined
      ? text
      : `${change > 0 ? notices.moreTime : notices.lessTime} ${text}`;
  }

  protected override willUpdate(changed: PropertyValues<this>): void {
    if (changed.has("asked")) {
      clearTimeout(this.#slowTimer);
      this.#late = undefined;
      if (this.asked !== undefined) {
        this.#tellLate("slow", TOLD_MILLISECONDS);
      }
    }
    if (changed.has("held")) {
      this.#isAllowed = false;
      this.#awaitMinimumTime();
    }
    const { snapshot } = this;
    this.#followUnsent(snapshot);
    if (!changed.has("snapshot")) {
      if (snapshot !== undefined && changed.has("comments")) {
        this.#followConnection(snapshot, snapshot);
      }
      return;
    }
    const last = changed.get("snapshot");
    if (snapshot?.state !== last?.state) {
      this.#awaitMinimumTime();
    }
    // Nothing of another attempt is told, nor compared with this one.
    const before = last?.attempt === snapshot?.attempt ? last : undefined;
    if (before === undefined) {
      this.#places.clear();
      this.#refusals = [];
      this.#elapsed = [];
      this.timesLeft = [];
      this.#connection = undefined;
      clearTimeout(this.#connectionTimer);
    }
    if (snapshot === undefined) {
      return;
    }
    const { item } = snapshot;
    if (item !== undefined) {
      const { items, first_number: first = 1, questions, titles } = item.moves;
      const place = titles?.[item.item] ?? numbersOf(item);
      if (place !== undefined) {
        this.#places.set(item.item, place);
      }
      for (const numbered of questionsOf(items, first, [], questions, titles)) {
        this.#places.set(numbered.item, numbered.title ?? numbered);
      }
    }
    if (snapshot.state !== before?.state) {
      clearTimeout(this.#resumedTimer);
      // The end of a break is told in the place of its screen.
      this.#isResumed =
        before?.state === "suspended" &&
        before.breaks?.state !== "running" &&
        !this.isAway &&
        snapshot.state === "in_progress";
      if (this.#isResumed) {
        this.#resumedTimer = setTimeout(() => {
          this.#isResumed = false;
          this.requestUpdate();
        }, PASSED_MILLISECONDS);
      }
    }
    this.#followRefusals(before, snapshot);
    this.#followTimes(before, snapshot);
    this.#followConnection(before, snapshot);
  }

  /** Notes whether the kernel lacks anything at `snapshot`, in a pause. */
  #followUnsent(snapshot: Snapshot | undefined): void {
    if (
      snapshot?.state !== "suspended" ||
      !(snapshot.isHolding || this.comments === "saving")
    ) {
      clearTimeout(this.#unsentTimer);
      this.#unsent = undefined;
    } else if (this.#unsent === undefined) {
      this.#unsent = "awaited";
      this.#unsentTimer = setTimeout(() => {
        this.#unsent = "told";
        this.requestUpdate();
      }, UNSENT_MILLISECONDS);
    }
  }

  /**
   * Takes up the answers refused since `before`, and drops those given again
   * and, at a move, those to another item than the one left that takes no
   * answer any more, of which the candidate was told while they were on it.
   */
  #followRefusals(before: Snapshot | undefined, snapshot: Snapshot): void {
    const left = before?.item?.item;
    const item = snapshot.item?.item;
    const hasMoved = item !== undefined && left !== undefined && item !== left;
    this.#refusals = [
      ...this.#refusals.filter(({ item: refused, response }) =>
        refused === item
          ? (heldFor(snapshot.saves, response) ?? "refused") === "refused"
          : !hasMoved ||
            refused === left ||
            snapshot.refusedItems.includes(refused),
      ),
      ...snapshot.refusals.slice(before?.refusals.length ?? 0),
    ];
  }

  /**
   * Tells each time that came to the delivery's warning minutes since
   * `before`, or appeared with less, or changed otherwise than by passing, for
   * a minute, or until half of it has gone, so that it says at most twice what
   * is left; and which parts' time was up at the last move, or closed the
   * question on screen.
   */
  #followTimes(before: Snapshot | undefined, snapshot: Snapshot): void {
    const placeOf = (of: Snapshot | undefined) =>
      of?.item === undefined ? undefined : this.#places.get(of.item.item);
    const limits = limitsShown(
      snapshot.timers,
      deliveryEndAhead(snapshot),
      placeOf(snapshot),
    );
    const earlier =
      before === undefined
        ? []
        : limitsShown(before.timers, deliveryEndAhead(before));
    const now = clocks();
    // What the times came to by passing, as each clock has it.
    const passed =
      before === undefined
        ? []
        : now.map((at, clock) =>
            limitsAfter(before, (at - (this.#seenAt[clock] ?? at)) / 1_000),
          );
    this.#seenAt = now;
    const warned = (seconds: number) =>
      isWithinWarning(seconds, snapshot.timeWarningMinutes);
    this.timesLeft = limits
      .filter(({ seconds }) => seconds > 0)
      .flatMap((limit): readonly ToldLimit[] => {
        const { identifier, seconds } = limit;
        const isOfPart = (other: { readonly identifier: string | undefined }) =>
          other.identifier === identifier;
        // A time that was not among those left: the whole test may have had no
        // limit until now, and a part one that the delivery's end cut short.
        const unseen = (left: readonly Limit[]) =>
          identifier === undefined
            ? before?.item === undefined
              ? undefined
              : Infinity
            : limit === limits.at(-1) && before?.timers.some(isOfPart)
              ? left.at(-1)?.seconds
              : undefined;
        const [change = 0] = passed
          .map(
            (left) =>
              seconds -
              (left.find(isOfPart)?.seconds ?? unseen(left) ?? seconds),
          )
          .sort((one, other) => Math.abs(one) - Math.abs(other));
        if (Math.abs(change) >= CHANGED_SECONDS) {
          return [{ ...limit, change }];
        }
        const previous = earlier.find(isOfPart);
        if (
          warned(seconds) &&
          (previous === undefined || !warned(previous.seconds))
        ) {
          return [limit];
        }
        const told = this.timesLeft.find(isOfPart);
        return told !== undefined &&
          told.seconds - seconds < Math.min(MINUTE_SECONDS, told.seconds / 2)
          ? [told]
          : [];
      });
    const elapsed = elapsedUnits(before, snapshot);
    const closing = closingUnits(snapshot);
    if (elapsed.length > 0) {
      this.#elapsed = elapsed.map((unit) => unitPlace(unit, placeOf(before)));
    } else if (closing.length > 0) {
      this.#elapsed = closing.map((unit) => unitPlace(unit, placeOf(snapshot)));
    } else if (snapshot.item?.item !== before?.item?.item) {
      this.#elapsed =
        snapshot.positionChange === "time_limit_elapsed" ? this.#elapsed : [];
    }
  }

  /** Tells `late` once `milliseconds` have passed, if nothing comes. */
  #tellLate(late: "slow" | "unloaded", milliseconds: number): void {
    this.#slowTimer = setTimeout(() => {
      this.#late = late;
      this.requestUpdate();
      if (late === "slow" && this.asked === "check") {
        this.#tellLate("unloaded", UNLOADED_MILLISECONDS - TOLD_MILLISECONDS);
      }
    }, milliseconds);
  }

  /**
   * Waits until the kernel allows what a minimum time holds back. The time
   * stands still while the attempt is suspended, after which the whole of what
   * the candidate was told is waited for again.
   */
  #awaitMinimumTime(): void {
    const { held } = this;
    clearTimeout(this.#minimumTimer);
    if (typeof held === "object" && this.snapshot?.state === "in_progress") {
      this.#minimumTimer = setTimeout(
        () => {
          this.#isAllowed = true;
          this.requestUpdate();
        },
        (Math.ceil(held.seconds) + SPARE_SECONDS) * 1_000,
      );
    }
  }

  /** Tells `connection` once `milliseconds` have passed, if nothing changes. */
  #tellAfter(milliseconds: number, connection: "offline" | undefined): void {
    this.#connectionTimer = setTimeout(() => {
      this.#connection = connection;
      this.requestUpdate();
    }, milliseconds);
  }

  /** Notes whether the connection went or came back since `before`. */
  #followConnection(before: Snapshot | undefined, snapshot: Snapshot): void {
    const wasConnected = before?.isConnected ?? true;
    if (!snapshot.isConnected) {
      if (this.#connection === "returned") {
        // In a pause the notice of the pause says all along what is not saved.
        if (snapshot.state !== "suspended") {
          this.#connection = "offline";
        }
      } else if (wasConnected && this.#connection !== "offline") {
        clearTimeout(this.#connectionTimer);
        this.#connection = undefined;
        this.#tellAfter(TOLD_MILLISECONDS, "offline");
      }
    } else if (
      this.#connection !== "offline" &&
      this.#connection !== "returned"
    ) {
      if (!wasConnected) {
        clearTimeout(this.#connectionTimer);
      }
    } else if (!this.#isSending) {
      this.#connection = "online";
      this.#tellAfter(PASSED_MILLISECONDS, undefined);
    } else {
      // What to do about an answer that could not be sent is told by itself.
      this.#connection =
        snapshot.unsentItems.length > 0 ? undefined : "returned";
    }
  }

  /** Whether something that the candidate gave is still to be saved. */
  get #isSending(): boolean {
    return this.snapshot?.isHolding === true || this.comments === "saving";
  }

  /** What is told of the connection. */
  #connectionNotices(snapshot: Snapshot): Notice[] {
    const { notices } = this.locale.strings;
    // The screen of a break tells it there, where no question is answered; a
    // suspended tenant's kernel has answered; and after the end nothing waits
    // for the network but what is still to be saved.
    if (
      this.#connection === undefined ||
      this.#connection === "returned" ||
      snapshot.isTenantSuspended ||
      snapshot.breaks?.state === "running" ||
      (snapshot.state === "completed" && !this.#isSending)
    ) {
      return [];
    }
    if (this.#connection === "online") {
      return [
        {
          key: "connection",
          text:
            snapshot.hasRefused || this.comments === "unsaved"
              ? notices.onlineUnsaved
              : notices.online,
        },
      ];
    }
    if (isTimeUp(snapshot)) {
      return [
        { key: "connection", text: notices.offlineTimeUp, isError: true },
      ];
    }
    const text =
      snapshot.state === "completed"
        ? notices.offlineOver
        : snapshot.state === "suspended"
          ? notices.offlineSuspended
          : this.asked === "end"
            ? notices.offlineEnd
            : this.asked === "move"
              ? notices.offlineMove
              : this.asked === "submission"
                ? notices.offlineCheck
                : notices.offline;
    return [this.#keptNotice("connection", text, notices.offlineUnstored)];
  }

  /**
   * The notice `key`, of `kept`, which says that the answers are kept, or of
   * `unstored` while the device has not taken one that the kernel lacks.
   */
  #keptNotice(key: string, kept: string, unstored: string): Notice {
    return this.snapshot?.hasUnstored === true
      ? { key, text: unstored, isError: true }
      : { key, text: kept };
  }

  /** What is told of a refusal, whose item may still take an answer. */
  #refusalNotice(
    { item, problem }: Refusal,
    { refusedItems }: Snapshot,
  ): Notice {
    const { unsaved } = this.locale.strings.notices;
    const reason =
      problem === undefined
        ? unsaved.elsewhere
        : problem.code === "attempt_not_in_progress"
          ? unsaved.ended
          : refusedItems.includes(item)
            ? unsaved.other
            : unsaved.closed;
    return {
      key: `refusal ${item}`,
      text: reason(this.#places.get(item)),
      isError: true,
    };
  }

  /** When what a minimum time holds back is allowed, or that it is now. */
  #minimumTimeText({ holds, seconds }: MinimumTimeHold): string {
    const { language, strings } = this.locale;
    const { notices } = strings;
    const [allowed, told] = (
      {
        test_end: [notices.endAllowed, notices.endAfterMinimumTime],
        test_part_end: [notices.partAllowed, notices.partAfterMinimumTime],
        move: [notices.moveAllowed, notices.moveAfterMinimumTime],
      } as const
    )[holds];
    if (this.#isAllowed) {
      return allowed;
    }
    const whole = Math.ceil(seconds);
    return told(
      whole < MINUTE_SECONDS
        ? duration(language, 0, whole)
        : duration(language, Math.ceil(whole / MINUTE_SECONDS), 0),
    );
  }

  /** What a sentence calls the part of the test known by `place`. */
  #named(place: UnitPlace): string {
    const { strings } = this.locale;
    return placeName(place, strings, strings.notices.question);
  }

  /** Every notice, the one that matters most last, nearest to the moves. */
  #notices(snapshot: Snapshot): Notice[] {
    const { language } = this.locale;
    const { notices } = this.locale.strings;
    const { held } = this;
    const { untilDeliveryEnd = 0 } = snapshot;
    const closing = minutesToClose(untilDeliveryEnd);
    return [
      ...(this.oneWay ? [{ key: "one-way", text: notices.noReturn }] : []),
      ...(this.#elapsed.length === 0
        ? []
        : [
            {
              key: "ended",
              text: notices.ended(
                new Intl.ListFormat(language).format(
                  this.#elapsed.map((place) => this.#named(place)),
                ),
              ),
            },
          ]),
      ...this.timesLeft.map((told) => ({
        key: `time ${told.identifier ?? ""}`,
        text: this.textOf(told),
      })),
      // One for each question, however often its answers were refused.
      ...new Map(
        this.#refusals
          // What the answer on screen breaks is told by itself.
          .filter(
            ({ item, response }) =>
              item !== snapshot.item?.item ||
              !Object.hasOwn(snapshot.brokenConstraints, response),
          )
          .map((refusal) => {
            const notice = this.#refusalNotice(refusal, snapshot);
            return [notice.key, notice];
          }),
      ).values(),
      ...this.lostAnswers.map((item) => ({
        key: `lost ${item}`,
        text: (snapshot.state === "completed"
          ? notices.unsaved.ended
          : notices.unsaved.closed)(this.#places.get(item)),
        isError: true,
      })),
      ...this.lostComments.map(({ item, isElsewhere }) => ({
        key: `comment ${item}`,
        text: (isElsewhere
          ? notices.unsaved.commentElsewhere
          : notices.unsaved.comment)(this.#places.get(item)),
        isError: true,
      })),
      ...(Object.keys(snapshot.brokenConstraints).length === 0
        ? []
        : [{ key: "invalid", text: notices.invalid, isError: true }]),
      ...this.#connectionNotices(snapshot),
      ...(snapshot.isUnavailable && this.#connection !== "offline"
        ? [
            isTimeUp(snapshot)
              ? {
                  key: "unavailable",
                  text: notices.unavailableTimeUp,
                  isError: true,
                }
              : this.#keptNotice(
                  "unavailable",
                  notices.unavailable,
                  notices.unavailableUnstored,
                ),
          ]
        : snapshot.isTenantSuspended
          ? [
              this.#keptNotice(
                "tenant-suspended",
                notices.tenantSuspended,
                notices.tenantSuspendedUnstored,
              ),
            ]
          : this.#late !== undefined &&
              snapshot.isConnected &&
              this.#connection !== "offline"
            ? [
                // An answer that this page alone holds would go with it.
                this.#late === "unloaded" && !snapshot.hasUnstored
                  ? { key: "unloaded", text: notices.unloaded, isError: true }
                  : { key: "slow", text: notices.slow },
              ]
            : []),
      ...(held === "answer"
        ? [{ key: "held", text: notices.held }]
        : typeof held === "object"
          ? [{ key: "minimum-time", text: this.#minimumTimeText(held) }]
          : []),
      ...snapshot.unsentItems.map((item) => ({
        key: `unsent ${item}`,
        text: notices.unsent(this.#places.get(item)),
        isError: true,
      })),
      ...(this.#isResumed ? [{ key: "resumed", text: notices.resumed }] : []),
      ...(snapshot.state === "suspended" && snapshot.breaks?.state !== "running"
        ? [
            ...(this.#unsent === "awaited"
              ? []
              : [
                  this.#unsent === undefined
                    ? { key: "suspended", text: notices.suspended }
                    : {
                        key: "suspended",
                        text: notices.suspendedUnsent,
                        isError: true,
                      },
                ]),
            ...(closing > 0 && isDeliveryEndNear(untilDeliveryEnd)
              ? [
                  {
                    key: "closes",
                    text: notices.closes(duration(language, closing, 0)),
                  },
                ]
              : []),
          ]
        : []),
    ];
  }

  protected override updated(): void {
    this.makeHeard?.();
  }

  protected override render() {
    const { snapshot } = this;
    // The status is always in the page, so that assistive technology follows
    // it before the first notice comes.
    return html`<div
      part="notices"
      role="status"
      aria-atomic="false"
      lang=${this.locale.language}
    >
      ${repeat(
        snapshot === undefined ? [] : this.#notices(snapshot),
        ({ key }) => key,
        ({ key, text, isError }) =>
          html`<p
            class="provatia-notice"
            data-notice=${key}
            data-tone=${isError === true ? "error" : "plain"}
          >
            <bdi>${text}</bdi>
          </p>`,
      )}
    </div>`;
  }
}

customElements.define("provatia-notices", ProvatiaNotices);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-notices": ProvatiaNotices;
  }
}
