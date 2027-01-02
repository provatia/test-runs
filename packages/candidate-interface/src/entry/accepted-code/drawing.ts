/**
 * What shows the pages of a candidate whose access code is accepted, from
 * waiting to the result: it loads the player and the device check as a page
 * needs them, and draws each page. It loads once a code is entered, so that
 * the entry page loads without it.
 */
import {
  type AttemptAccess,
  type ProblemCode,
  whenShownAfter,
} from "@provatia/platform-client";
import { forgetVolume } from "@provatia/player-components/last-volume";
import { loadLocale } from "@provatia/player-components/load-locale";
import {
  adoptStyles,
  html,
  type LitElement,
  nothing,
  type TemplateResult,
} from "lit";

import type { Language, Locale, Strings } from "../../locales/locale.ts";
import { ENTRY_TOKEN_KEY, retry, show, type Way } from "../flow.ts";
import { messagePage } from "../pages.ts";
import { type EnteredView, entryOf, type View } from "../views.ts";
import { BEFORE_START_STYLES, startPage, waitingPage } from "./before-start.ts";
import { END_STYLES, endPage } from "./end-page.ts";
import * as steps from "./flow.ts";
import { otherCodeDialog } from "./other-code.ts";
import {
  attemptPage,
  PLAYER_STYLES,
  type PlayerActions,
  type PlayerLocale,
  type PlayerModule,
  playerOf,
  reviewPage,
} from "./player-pages.ts";
import {
  type Download,
  RESULT_STYLES,
  type ResultActions,
  resultPage,
} from "./results.ts";
import { tellTurn } from "./turn.ts";

/** What is said of a refused download beyond that it failed, by its code. */
const REFUSED: Partial<Record<ProblemCode, Download>> = {
  not_found: "withdrawn",
  organization_suspended: "suspended",
  report_not_printable: "unprintable",
};

/** The styles of these pages, which the interface adopts as they load. */
const STYLES = [
  ...RESULT_STYLES,
  BEFORE_START_STYLES,
  ...END_STYLES,
  PLAYER_STYLES,
];

function titleOf(strings: Strings, view: EnteredView): string {
  switch (view.page) {
    case "end":
      return view.end === undefined
        ? strings.result.title
        : strings.end[view.end];
    case "start":
      return strings.start.start;
    default:
      return strings[view.page].title;
  }
}

/** Saves `content` as the file `name`, which the browser downloads. */
function save(content: Blob, name: string): void {
  const address = URL.createObjectURL(content);
  const link = document.createElement("a");
  link.href = address;
  link.download = name;
  link.click();
  // The browser has taken the file once the click is handled.
  setTimeout(() => URL.revokeObjectURL(address));
}

/** The lock that each open tab of a browser shares once a code is entered in it. */
const ENTERED = "provatia-entered";

/** The state of the entry of the tab's history that an attempt adds to it. */
const IN_ATTEMPT = "provatia-attempt";

/**
 * Gives the browser's Back an entry of the tab's history to take, unless the
 * tab stands at one, or at an access code opened in it, which is no Back.
 * Without it, a swipe from the edge of a phone closes a tab that was opened at
 * this page, and the entry with it.
 */
function keepTab(): void {
  if (history.state !== IN_ATTEMPT && location.hash === "") {
    history.pushState(IN_ATTEMPT, "");
  }
}

/** The pages of a candidate whose code is accepted. */
export class EnteredPages {
  /** The steps that lead to these pages. */
  readonly steps = steps;

  /** Tells the entry page of a turn that is still to come. */
  readonly tellTurn = tellTurn;

  /** The element that shows them. */
  readonly #page: LitElement;

  /** The way of the candidate, which the controls of the pages lead on. */
  readonly #way: Way;

  /** The player, once it has loaded. */
  #player: PlayerModule | undefined;

  /** The player's own locale of each language of the pages, once loaded. */
  readonly #playerLocales = new Map<Language, PlayerLocale>();

  /** The strings the player is given, in the language of the pages. */
  #playerLocale: PlayerLocale | undefined;

  /** Where the download stands of each score report not there, by its number. */
  readonly #downloads = new Map<string, Download>();

  /** Calls off the next drawing of the page as it stands. */
  #callOffDrawing: (() => void) | undefined;

  constructor(page: LitElement, way: Way) {
    this.#page = page;
    this.#way = way;
    const { elementStyles } = page.constructor as typeof LitElement;
    adoptStyles(page.renderRoot as ShadowRoot, [...elementStyles, ...STYLES]);
    way.leaveAttempt = async () =>
      page.renderRoot.querySelector("provatia-player")?.leaveEnded();
    for (const press of ["click", "keydown"]) {
      page.addEventListener(press, () => (way.hasActed = true), true);
    }
    // A browser has no locks for a page that is served without TLS.
    if ("locks" in navigator) {
      void navigator.locks.request(
        ENTERED,
        { mode: "shared" },
        () => new Promise(() => undefined),
      );
    }
  }

  /** Loads the player, with its words in `language`. */
  async loadPlayer(language: Language): Promise<void> {
    [this.#player] = await Promise.all([
      import("@provatia/player"),
      this.#loadPlayerLocale(language),
    ]);
  }

  /**
   * Loads the device check, with the player's words in `language` for its
   * control of the volume, for the waiting or start page of an examination
   * that asks for one, so that the candidates of the others do without it;
   * and has the device forget an attempt that goes on in another browser.
   * The browser's Back leaves an attempt where it is.
   */
  async prepare(view: EnteredView, language: Language): Promise<void> {
    if (view.page === "attempt") {
      keepTab();
      addEventListener("popstate", keepTab);
    } else {
      removeEventListener("popstate", keepTab);
    }
    if (view.page === "elsewhere") {
      void this.#forget().catch(() => undefined);
    }
    if (
      (view.page === "waiting" || view.page === "start") &&
      view.entry.device_check !== "none"
    ) {
      await Promise.all([
        import("../device-check/device-check.ts"),
        this.#loadPlayerLocale(language),
      ]);
    }
  }

  /** Has the recordings of the tab's next candidate start at the whole volume. */
  forgetVolume(): void {
    forgetVolume();
  }

  /**
   * Has the focus on a start code just refused, selected, to be typed again,
   * where `view` says so after `before`, and answers whether it does.
   */
  focusRefusedCode(before: View, view: View): boolean {
    const isRefused =
      view.page === "start" &&
      before.page === "start" &&
      before.isStarting &&
      (view.refusal === "startCodeWrong" ||
        view.refusal === "startCodeNotReleased");
    if (isRefused) {
      const field =
        this.#page.renderRoot.querySelector<HTMLInputElement>("#start-code");
      field?.focus();
      field?.select();
    }
    return isRefused;
  }

  title(view: EnteredView, { strings }: Locale): string {
    return titleOf(strings, view);
  }

  /** The page `view`, in `locale`, and what is said over it. */
  page(view: EnteredView, locale: Locale): TemplateResult {
    this.#callOffDrawing?.();
    if (view.page !== "attempt") {
      // An hour that passes while the page is open is told no more.
      this.#callOffDrawing = whenShownAfter(60_000, () => {
        this.#page.requestUpdate();
      });
    }
    return html`${this.#pageOf(view, locale)} ${this.#otherCode(locale)}`;
  }

  /**
   * What is said over a page to whoever opened another access code in the tab
   * while it holds an entry, until they go on with that entry.
   */
  #otherCode({ strings }: Locale): TemplateResult | typeof nothing {
    const way = this.#way;
    const page = this.#page;
    const entry = entryOf(way.entry);
    if (
      !way.isOtherCodeOpened ||
      entry === undefined ||
      way.options.storage.getItem(ENTRY_TOKEN_KEY) === null
    ) {
      return nothing;
    }
    void page.updateComplete.then(() => {
      page.renderRoot
        .querySelector<HTMLDialogElement>("#other-code:not([open])")
        ?.showModal();
    });
    return otherCodeDialog(strings.otherCode, entry.name, () => {
      way.isOtherCodeOpened = false;
      page.requestUpdate();
    });
  }

  /** The page `view`, in `locale`, alone. */
  #pageOf(
    view: EnteredView,
    locale: Locale,
  ): TemplateResult | typeof nothing | undefined {
    const way = this.#way;
    const { strings } = locale;
    const actions: ResultActions = {
      onReview: (attempt) => {
        void steps.review(way, attempt);
      },
      onReport: (number) => {
        void this.#download(number, locale);
      },
      downloads: this.#downloads,
    };
    const mayEnterAgain = (title: string, explanation: string) =>
      html`<main>
        ${messagePage(title, [explanation], {
          label: strings.toEntry,
          onPress: () => {
            steps.goBack(way);
          },
        })}
      </main>`;
    switch (view.page) {
      case "admissionOver":
      case "elsewhere":
      case "refused":
      case "waitingElsewhere":
        return mayEnterAgain(
          strings[view.page].title,
          strings[view.page].explanation,
        );
      case "closed":
        return mayEnterAgain(
          strings.closed.title,
          !view.isTaken
            ? strings.closed.notTaken
            : view.candidatesRead === "nothing"
              ? strings.closed.notShown
              : strings.closed.notReleased,
        );
      case "waiting":
        return html`<main>${waitingPage(locale, view, actions)}</main>`;
      case "start":
        return html`<main>
          ${startPage(
            locale,
            view,
            (startCode) => {
              void steps.startAttempt(way, startCode);
            },
            actions,
            this.#playerLocales.get(locale.language),
          )}
        </main>`;
      case "attempt":
        return attemptPage(
          strings.attempt,
          this.#playerOf(locale, view.access, {
            onRefused: () => {
              void steps.retake(way);
            },
            onUnopened: () => {
              show(way, { page: "unanswered" });
            },
          }),
        );
      case "serviceSuspended": {
        const { title, explanation } = strings.serviceSuspended;
        return html`<main>
          ${messagePage(title, [explanation], {
            label: strings.entry.retry,
            onPress: () => {
              void retry(way);
            },
          })}
        </main>`;
      }
      case "end": {
        const { unconfirmed = [] } = view;
        const words =
          unconfirmed.length === 0 ? undefined : this.#stringsOf(locale);
        return html`<main>
          ${endPage(
            locale,
            view,
            {
              onReview: actions.onReview,
              onChoose: (chosen) => {
                void steps.choose(way, chosen);
              },
            },
            this.#organization,
            unconfirmed.flatMap(
              (place) =>
                words?.strings.notices.unsaved.unconfirmed(place) ?? [],
            ),
          )}
        </main>`;
      }
      case "result":
        return html`<main>
          ${resultPage(locale, view, actions, way.entry)}
        </main>`;
      case "review":
        return reviewPage(
          strings.review,
          this.#playerOf(locale, view.access, {
            onRefused: () => {
              void steps.review(way, view.access.attempt);
            },
            onUnopened: () => {
              void steps.showResults(way, view.access.attempt);
            },
          }),
          () => {
            void steps.showResults(way);
          },
        );
    }
  }

  /** The name of the organisation that holds the candidate's examination. */
  get #organization(): string | undefined {
    return this.#way.entry?.organization_name;
  }

  /**
   * Downloads the score report numbered `number`, printed in the language of
   * the pages, with its dates in the time zone of the browser.
   */
  async #download(
    number: string,
    { language, strings }: Locale,
  ): Promise<void> {
    if (this.#downloads.get(number) === "awaited") {
      return;
    }
    const way = this.#way;
    this.#downloads.set(number, "awaited");
    this.#page.requestUpdate();
    const { timeZone } = Intl.DateTimeFormat().resolvedOptions();
    const printed = { language, time_zone: timeZone };
    const answer = await steps.downloadReport(way, number, printed);
    this.#downloads.delete(number);
    if (answer?.ok === true) {
      save(answer.value, `${strings.result.reportFile(number)}.pdf`);
    } else if (answer !== undefined) {
      const code = answer.problem?.code;
      this.#downloads.set(number, (code && REFUSED[code]) ?? "failed");
    }
    this.#page.requestUpdate();
  }

  /**
   * Drops the highlights, the notes, the answers, the flags, and the supports
   * this device holds of an attempt that continues on another
   * (specs/player/attempt-controller "Highlights and notes leave the device" and
   * "Responses leave a browser the attempt has left", specs/player/shell
   * "Flagged questions"), also from a page loaded again since, which has not
   * loaded the player. A highlight the device cannot remove is removed with
   * the next attempt opened here. Another tab of this browser, where the
   * attempt may go on, holds the same, and keeps it.
   */
  async #forget(): Promise<void> {
    const { held = [] } =
      "locks" in navigator ? await navigator.locks.query() : {};
    if (held.filter(({ name }) => name === ENTERED).length > 1) {
      return;
    }
    const player = await import("@provatia/player");
    player.forgetFlagsAndSupports();
    await Promise.all([
      player.forgetHighlights(),
      player.forgetHeldResponses(),
    ]);
  }

  async #loadPlayerLocale(language: Language): Promise<void> {
    if (!this.#playerLocales.has(language)) {
      this.#playerLocales.set(language, await loadLocale([language]));
    }
  }

  /**
   * The strings of the player in the language of `locale`, the pages', whose
   * button names the examination, once loaded.
   */
  #stringsOf({ language, strings }: Locale): PlayerLocale | undefined {
    const locale = this.#playerLocales.get(language);
    if (locale === undefined) {
      // The pages changed language since the player loaded.
      void this.#loadPlayerLocale(language).then(
        () => {
          this.#page.requestUpdate();
        },
        // The player stays unshown, and the next page asks again.
        () => undefined,
      );
      return undefined;
    }
    if (this.#playerLocale?.language !== language) {
      this.#playerLocale = {
        ...locale,
        strings: {
          ...locale.strings,
          navigation: {
            ...locale.strings.navigation,
            endTest: strings.attempt.end,
          },
        },
      };
    }
    return this.#playerLocale;
  }

  /** The player of the attempt `access` gives, or of its review. */
  #playerOf(
    locale: Locale,
    access: AttemptAccess,
    whereNotShown: Pick<PlayerActions, "onRefused" | "onUnopened">,
  ): TemplateResult | typeof nothing {
    const player = this.#player;
    const strings = this.#stringsOf(locale);
    return player === undefined || strings === undefined
      ? nothing
      : playerOf(player, strings, access, {
          onCompleted: (change, allSaved) => {
            void steps.complete(this.#way, change, allSaved);
          },
          ...whereNotShown,
        });
  }
}
