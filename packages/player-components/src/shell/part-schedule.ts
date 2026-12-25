/**
 * What the schedule of test parts tells the candidate in place of a
 * question (`specs/player/shell` "Waiting for a test part to open" and "Test
 * parts closed before the start"). It loads with the first attempt that has
 * a schedule to tell of, as `@provatia/player-components/part-schedule`.
 */
import type {
  AttemptStatus,
  AwaitedTestPart,
  NamedTestPart,
  Snapshot,
} from "@provatia/attempt-controller";
import { FOCUS } from "@provatia/tokens/parts/focus";
import { NOTICE } from "@provatia/tokens/parts/notice";
import { css, html, nothing } from "lit";

import { LoadedWords } from "../locales/loaded-words.js";
import { LocalizedElement } from "../localized-element.js";
import { TEXT_STYLES } from "./text-styles.js";
import { clock } from "./time-left.js";

/** What the component reads of the attempt's status. */
type PartScheduleStatus = Pick<
  AttemptStatus,
  "awaiting_test_part" | "test_parts_closed_before_start"
>;

/** What the component reads of a snapshot of the attempt controller. */
export interface PartScheduleSnapshot extends Pick<
  Snapshot,
  "positionChange" | "untilOpening"
> {
  readonly status?: PartScheduleStatus;
}

/**
 * What the schedule of test parts tells of the attempt in `snapshot`.
 * While the attempt awaits the opening of a test part: the part's title,
 * which takes the focus where the part before ended, the time of day it
 * opens in the time zone of the device, written as `language` writes it, and
 * the time until then, which assistive technology does not announce as it
 * changes. While a part is awaited, or before the candidate first moves,
 * the test parts that closed before the candidate started, and that no time
 * is added for them. And, in a status region, that the part awaited has
 * opened, until the candidate moves from its first question. Its
 * `updateComplete` settles once it shows its words, which load with it.
 *
 * @example
 * ```ts
 * import { loadLocale } from "@provatia/player-components";
 * import "@provatia/player-components/part-schedule";
 *
 * const schedule = document.createElement("provatia-part-schedule");
 * schedule.locale = await loadLocale(["id"]);
 * schedule.snapshot = {
 *   positionChange: "started",
 *   untilOpening: 900,
 *   status: {
 *     awaiting_test_part: {
 *       identifier: "english",
 *       title: "Bahasa Inggris",
 *       opens_at: "2026-12-19T02:25:00Z",
 *     },
 *   },
 * };
 * document.body.append(schedule);
 * ```
 */
export class ProvatiaPartSchedule extends LocalizedElement {
  static override properties = {
    snapshot: { attribute: false },
  };

  static override styles = [
    TEXT_STYLES,
    FOCUS,
    NOTICE,
    css`
      :host {
        color: var(--provatia-semantic-color-text-default);
        font-size: var(--provatia-semantic-font-size-body);
      }
      div {
        display: grid;
        gap: var(--provatia-semantic-space-gap-medium);
      }
      div:has(> :not(:empty)) {
        margin-block-end: var(--provatia-semantic-space-gap-section);
      }
      h2 {
        margin: 0;
        font-size: var(--provatia-semantic-font-size-heading);
        font-weight: var(--provatia-semantic-font-weight-heading);
        letter-spacing: var(--provatia-semantic-font-tracking-heading);
        line-height: var(--provatia-semantic-font-line-height-heading);
      }
      .left {
        font-variant-numeric: tabular-nums;
      }
      /* An empty status takes no place, and stays to be heard. */
      p:empty {
        position: absolute;
      }
    `,
  ];

  /**
   * The attempt as the attempt controller exposes it, of which the
   * component reads what it shows, or `undefined` before it opens.
   */
  declare snapshot: PartScheduleSnapshot | undefined;

  readonly #words = new LoadedWords(this, "partSchedule", {
    en: async () =>
      (await import("../locales/part-schedule-english.js"))
        .ENGLISH_PART_SCHEDULE,
    id: async () =>
      (await import("../locales/part-schedule-indonesian.js"))
        .INDONESIAN_PART_SCHEDULE,
  });
  /** The part last awaited, which is told to have opened once it has. */
  #lastAwaited: AwaitedTestPart | undefined;
  /** Whether its title is to take the focus once it is shown. */
  #isFocusAsked = false;

  constructor() {
    super();
    this.snapshot = undefined;
  }

  /** Settles once the component shows its words, where they load. */
  protected override async getUpdateComplete(): Promise<boolean> {
    await super.getUpdateComplete();
    await this.#words.loading;
    return super.getUpdateComplete();
  }

  protected override willUpdate(): void {
    const awaited = this.snapshot?.status?.awaiting_test_part;
    if (
      awaited !== undefined &&
      awaited.identifier !== this.#lastAwaited?.identifier
    ) {
      // As the attempt opens, the focus stays where the page has it.
      this.#isFocusAsked = this.snapshot?.positionChange !== "started";
    }
    this.#lastAwaited = awaited ?? this.#lastAwaited;
  }

  protected override updated(): void {
    const heading = this.renderRoot.querySelector("h2");
    if (this.#isFocusAsked && heading !== null) {
      this.#isFocusAsked = false;
      heading.focus();
    }
  }

  protected override render() {
    const snapshot = this.snapshot;
    const locale = this.#words.locale();
    if (locale === undefined || snapshot === undefined) {
      return nothing;
    }
    const { language, strings } = locale;
    const words = strings.partSchedule;
    const { status, positionChange } = snapshot;
    const awaited = status?.awaiting_test_part;
    const closed =
      awaited !== undefined || positionChange === "started"
        ? (status?.test_parts_closed_before_start ?? [])
        : [];
    const opened =
      awaited === undefined && positionChange === "test_part_opened"
        ? this.#lastAwaited
        : undefined;
    const name = (part: NamedTestPart) => part.title ?? words.untitled;
    const said = opened === undefined ? nothing : words.opened(name(opened));
    return html`<div lang=${language}>
      ${
        awaited === undefined
          ? nothing
          : html`<h2 tabindex="-1">
                <bdi lang=${awaited.title === undefined ? nothing : ""}
                  >${name(awaited)}</bdi
                >
              </h2>
              <p>
                ${words.opensAt(
                  new Intl.DateTimeFormat(language, {
                    timeStyle: "short",
                  }).format(new Date(awaited.opens_at)),
                )}
              </p>
              <p class="left">
                ${words.left(
                  clock(snapshot.untilOpening ?? 0, strings.timers.separator),
                )}
              </p>
              <p>${words.waiting}</p>`
      }
      ${
        closed.length === 0
          ? nothing
          : html`<p class="provatia-notice">
              ${words.closedBeforeStart(
                new Intl.ListFormat(language).format(
                  closed.map((part) => part.title ?? part.identifier),
                ),
                closed.length,
              )}
            </p>`
      }
      <p role="status">${said}</p>
    </div>`;
  }
}

customElements.define("provatia-part-schedule", ProvatiaPartSchedule);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-part-schedule": ProvatiaPartSchedule;
  }
}
