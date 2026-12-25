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
import type { QuestionNumbers } from "../locales/locale.js";
import { numbersOf, questionsOf } from "./questions.js";
import { TEXT_STYLES } from "./text-styles.js";
import { isWithinWarning, MINUTE_SECONDS, unitName } from "./time-left.js";
import { limitsShown } from "./timers.js";
import { UNLOADED_MILLISECONDS } from "./waits.js";
import { LocalizedElement } from "../localized-element.js";

/**
 * How long the connection is gone before the candidate is told, since one
 * that is back at once asks nothing of them.
 */
const OFFLINE_MILLISECONDS = 3_000;

/**
 * How long the candidate is told that the connection is back. Chosen: time to
 * read one sentence unhurried, after which the save indicator still says
 * whether the answers are saved.
 */
const ONLINE_MILLISECONDS = 6_000;

/** How long a request of the candidate waits before they are told that it goes on. */
const SLOW_MILLISECONDS = 3_000;

/** The time left of a part of the test, or of all of it, as it was told. */
interface TimeLeft {
  readonly name: string | undefined;
  readonly seconds: number;
}

/**
 * What the kernel refused because a minimum time has not passed: the end of
 * the test, that of a test part that another follows, or a move from the
 * question on screen; and the seconds until it has.
 */
export interface MinimumTimeHold {
  readonly holds: "test_end" | "test_part_end" | "move";
  readonly seconds: number;
}

/** What a notice says, and whether it is of something that went wrong. */
interface Notice {
  readonly key: string;
  readonly text: string;
  readonly isError?: boolean;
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
 * What the candidate has to know besides the question, each in a notice that
 * needs no dismissal, as the attempt controller's snapshots show it:
 *
 * - that the connection is gone, once it has been for 3 seconds, what becomes
 *   of their answers and of what they asked for, and that it is back;
 * - that what they asked for goes on by itself, once it has taken 3 seconds,
 *   and to load the page again where a page of the player has not loaded
 *   within 30;
 * - that the minutes the delivery warns at are left of the test or of a part
 *   of it, for one minute,
 *   and that the time of a part was up, until the next move;
 * - that they cannot come back to a question, where the host says so;
 * - which answer the kernel did not take, by the number of its question, and
 *   why, until it is given again or the candidate moves on, and that the one
 *   on screen breaks a constraint of its question;
 * - on which questions left an answer was not given to the kernel, or their
 *   comment not taken by it, as the host says;
 * - that an answer must be given, or given again, before going on, in how
 *   many minutes the end they asked for is allowed, and that the attempt is
 *   suspended.
 *
 * The screen of a break says that the attempt stands still for it, and whether
 * the connection is gone meanwhile.
 *
 * Assistive technology announces each as it appears, and no other with it.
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
    asked: { attribute: false },
    held: { attribute: false },
    minimumTimeHold: { attribute: false },
    oneWay: { attribute: false },
    lostAnswers: { attribute: false },
    lostComments: { attribute: false },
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
    `,
  ];

  /** The attempt as it stands. */
  declare snapshot: Snapshot | undefined;

  /**
   * What the candidate asked for that has not come yet, if anything: a move or
   * the end, which the kernel answers, or the page before either, which loads.
   */
  declare asked: "move" | "end" | "check" | undefined;

  /** Whether the kernel refused to go on until the question is answered. */
  declare held: boolean;

  /**
   * What the kernel refused last because a minimum time has not passed, if
   * anything.
   */
  declare minimumTimeHold: MinimumTimeHold | undefined;

  /**
   * Whether the candidate is told that they cannot come back to a question,
   * as at the start of a part navigated in linear mode.
   */
  declare oneWay: boolean;

  /** The items left with an answer that was not given to the kernel. */
  declare lostAnswers: readonly ItemKey[];

  /** The items left whose comment the kernel did not take. */
  declare lostComments: readonly ItemKey[];

  /** The numbers of each item with one the candidate could open, by its key. */
  readonly #numbers = new Map<ItemKey, QuestionNumbers>();
  /** The answers the kernel did not take, of which the candidate is told. */
  #refusals: readonly Refusal[] = [];
  /** The titles of the parts whose time was up at the last move. */
  #elapsed: readonly string[] = [];
  /** The times left that are told. */
  #timesLeft: readonly TimeLeft[] = [];
  /** Whether the candidate is told that the connection is gone, or is back. */
  #connection: "offline" | "online" | undefined;
  /**
   * Waits before the candidate is told that the connection is gone, or no
   * longer that it is back.
   */
  #connectionTimer: ReturnType<typeof setTimeout> | undefined;
  /** What is told of the time that what the candidate asked for has taken. */
  #late: "slow" | "unloaded" | undefined;
  /** Waits before the candidate is told that it has. */
  #slowTimer: ReturnType<typeof setTimeout> | undefined;

  constructor() {
    super();
    this.snapshot = undefined;
    this.asked = undefined;
    this.held = false;
    this.minimumTimeHold = undefined;
    this.oneWay = false;
    this.lostAnswers = [];
    this.lostComments = [];
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    clearTimeout(this.#connectionTimer);
    this.#connectionTimer = undefined;
    clearTimeout(this.#slowTimer);
  }

  protected override willUpdate(changed: PropertyValues<this>): void {
    if (changed.has("asked")) {
      clearTimeout(this.#slowTimer);
      this.#late = undefined;
      if (this.asked !== undefined) {
        this.#tellLate("slow", SLOW_MILLISECONDS);
      }
    }
    if (!changed.has("snapshot")) {
      return;
    }
    const { snapshot } = this;
    const before = changed.get("snapshot");
    if (snapshot === undefined || snapshot.attempt !== before?.attempt) {
      this.#numbers.clear();
      this.#refusals = [];
      this.#elapsed = [];
      this.#timesLeft = [];
      this.#connection = undefined;
    }
    if (snapshot === undefined) {
      return;
    }
    const { item } = snapshot;
    if (item !== undefined) {
      const { items, first_number: first = 1, questions, titles } = item.moves;
      const numbers = numbersOf(item);
      if (numbers !== undefined) {
        this.#numbers.set(item.item, numbers);
      }
      for (const numbered of questionsOf(items, first, [], questions, titles)) {
        if (numbered.count > 0) {
          this.#numbers.set(numbered.item, numbered);
        }
      }
    }
    this.#followRefusals(before, snapshot);
    this.#followTimes(before, snapshot);
    this.#followConnection(before, snapshot);
  }

  /**
   * Takes up the answers refused since `before`, and drops those given again
   * and, at a move, those to another item than the one left, of which the
   * candidate was told while they were on it.
   */
  #followRefusals(before: Snapshot | undefined, snapshot: Snapshot): void {
    const left = before?.item?.item;
    const item = snapshot.item?.item;
    const hasMoved = item !== undefined && left !== undefined && item !== left;
    this.#refusals = [
      ...this.#refusals.filter(
        (refusal) =>
          (!hasMoved || refusal.item === left) &&
          (refusal.item !== item ||
            (heldFor(snapshot.saves, refusal.response) ?? "refused") ===
              "refused"),
      ),
      ...snapshot.refusals.slice(before?.refusals.length ?? 0),
    ];
  }

  /**
   * Tells each time that came to the delivery's warning minutes since
   * `before`, or appeared with
   * less, for a minute, and which parts' time was up at the last move.
   */
  #followTimes(before: Snapshot | undefined, snapshot: Snapshot): void {
    const limits = limitsShown(snapshot.timers, snapshot.untilDeliveryEnd);
    const earlier = limitsShown(before?.timers ?? [], before?.untilDeliveryEnd);
    const warned = (seconds: number) =>
      isWithinWarning(seconds, snapshot.timeWarningMinutes);
    this.#timesLeft = limits
      .filter(({ seconds }) => seconds > 0 && warned(seconds))
      .flatMap(({ name, seconds }) => {
        const told = this.#timesLeft.find((time) => time.name === name);
        const previous = earlier.find((time) => time.name === name)?.seconds;
        if (previous === undefined || !warned(previous)) {
          return [{ name, seconds }];
        }
        return told !== undefined && told.seconds - seconds < MINUTE_SECONDS
          ? [told]
          : [];
      });
    const elapsed = elapsedUnits(before, snapshot);
    if (elapsed.length > 0) {
      this.#elapsed = elapsed.map(unitName);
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
        this.#tellLate("unloaded", UNLOADED_MILLISECONDS - SLOW_MILLISECONDS);
      }
    }, milliseconds);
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
      if (wasConnected) {
        clearTimeout(this.#connectionTimer);
        this.#connection = undefined;
        this.#tellAfter(OFFLINE_MILLISECONDS, "offline");
      }
    } else if (this.#connection !== "offline") {
      if (!wasConnected) {
        clearTimeout(this.#connectionTimer);
      }
    } else if (!snapshot.isHolding) {
      this.#connection = "online";
      this.#tellAfter(ONLINE_MILLISECONDS, undefined);
    } else if (snapshot.hasUnsent) {
      // What to do about the answer still held is told by itself.
      this.#connection = undefined;
    }
  }

  /** What is told of the connection. */
  #connectionNotices(snapshot: Snapshot): Notice[] {
    const { notices } = this.locale.strings;
    // The screen of a break tells it there, where no question is answered;
    // and a suspended tenant's kernel has answered.
    if (
      this.#connection === undefined ||
      snapshot.isTenantSuspended ||
      snapshot.breaks?.state === "running"
    ) {
      return [];
    }
    if (this.#connection === "online") {
      return [
        {
          key: "connection",
          text: snapshot.hasRefused ? notices.onlineUnsaved : notices.online,
        },
      ];
    }
    const text =
      this.asked === "end"
        ? notices.offlineEnd
        : this.asked === "move"
          ? notices.offlineMove
          : notices.offline;
    return [
      {
        key: "connection",
        ...(snapshot.hasUnstored
          ? { text: notices.offlineUnstored, isError: true }
          : { text }),
      },
    ];
  }

  /** What is told of a refusal. */
  #refusalNotice({ item, problem }: Refusal): Notice {
    const { unsaved } = this.locale.strings.notices;
    const reason =
      problem.code === "item_not_open"
        ? unsaved.closed
        : problem.code === "attempt_not_in_progress"
          ? unsaved.ended
          : unsaved.other;
    return {
      key: `refusal ${item}`,
      text: reason(this.#numbers.get(item)),
      isError: true,
    };
  }

  /** When what a minimum time holds back is allowed, in words. */
  #minimumTimeText({ holds, seconds }: MinimumTimeHold): string {
    const { notices } = this.locale.strings;
    const told = {
      test_end: notices.endAfterMinimumTime,
      test_part_end: notices.partAfterMinimumTime,
      move: notices.moveAfterMinimumTime,
    }[holds];
    const whole = Math.ceil(seconds);
    return whole < MINUTE_SECONDS
      ? told(whole, "second")
      : told(Math.ceil(whole / MINUTE_SECONDS), "minute");
  }

  /** Every notice, the one that matters most last, nearest to the moves. */
  #notices(snapshot: Snapshot): Notice[] {
    const { language } = this.locale;
    const { notices } = this.locale.strings;
    return [
      ...(this.oneWay ? [{ key: "one-way", text: notices.noReturn }] : []),
      ...(this.#elapsed.length === 0
        ? []
        : [
            {
              key: "ended",
              text: notices.ended(
                new Intl.ListFormat(language).format(this.#elapsed),
              ),
            },
          ]),
      ...this.#timesLeft.map(({ name, seconds }) => {
        const minutes = Math.ceil(seconds / MINUTE_SECONDS);
        return {
          key: `time ${name ?? ""}`,
          text:
            name === undefined
              ? notices.minutesLeft(minutes)
              : notices.minutesLeftFor(minutes, name),
        };
      }),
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
            const notice = this.#refusalNotice(refusal);
            return [notice.key, notice];
          }),
      ).values(),
      ...this.lostAnswers.map((item) => ({
        key: `lost ${item}`,
        text: (snapshot.state === "completed"
          ? notices.unsaved.ended
          : notices.unsaved.closed)(this.#numbers.get(item)),
        isError: true,
      })),
      ...this.lostComments.map((item) => ({
        key: `comment ${item}`,
        text: notices.unsaved.comment(this.#numbers.get(item)),
        isError: true,
      })),
      ...(Object.keys(snapshot.brokenConstraints).length === 0
        ? []
        : [{ key: "invalid", text: notices.invalid, isError: true }]),
      ...this.#connectionNotices(snapshot),
      ...(snapshot.isUnavailable && this.#connection !== "offline"
        ? [{ key: "unavailable", text: notices.unavailable }]
        : snapshot.isTenantSuspended
          ? [{ key: "tenant-suspended", text: notices.tenantSuspended }]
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
      ...(this.held ? [{ key: "held", text: notices.held }] : []),
      ...(this.minimumTimeHold === undefined
        ? []
        : [
            {
              key: "minimum-time",
              text: this.#minimumTimeText(this.minimumTimeHold),
            },
          ]),
      ...(snapshot.hasUnsent
        ? [{ key: "unsent", text: notices.unsent, isError: true }]
        : []),
      ...(snapshot.state === "suspended" && snapshot.breaks?.state !== "running"
        ? [{ key: "suspended", text: notices.suspended }]
        : []),
    ];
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
