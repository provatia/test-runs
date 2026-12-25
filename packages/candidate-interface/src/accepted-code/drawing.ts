/**
 * What shows the pages of a candidate whose access code is accepted, from
 * waiting to the result: it loads the player, the device check, and the
 * score report as a page needs them, and draws each page. It loads once a
 * code is entered, so that the entry page loads without it.
 */
import type { AttemptAccess } from "@provatia/platform-client";
import { forgetVolume } from "@provatia/player-components/last-volume";
import { loadLocale } from "@provatia/player-components/load-locale";
import {
  type CSSResultOrNative,
  html,
  nothing,
  type TemplateResult,
} from "lit";

import {
  attemptPage,
  endPage,
  type PlayerLocale,
  type PlayerModule,
  playerOf,
  type ResultActions,
  resultPage,
  reviewPage,
  startPage,
  STYLES,
  titleOf,
  waitingPage,
} from "./pages.ts";
import type { CandidateFlow, View } from "../flow.ts";
import type { Language, Locale } from "../locales/locale.ts";
import { messagePage } from "../pages.ts";

/** The page and the document of a score report. */
type ReportDocument = typeof import("../report-document.ts");

/** The page of a candidate whose code is accepted. */
export type EnteredView = Extract<
  View,
  {
    readonly page:
      | "attempt"
      | "end"
      | "report"
      | "result"
      | "review"
      | "serviceSuspended"
      | "start"
      | "waiting";
  }
>;

/** What the pages are given by the element that holds them. */
interface Holder {
  /** The way of the candidate, which the controls of the pages lead on. */
  readonly flow: CandidateFlow;
  /** Adds `styles` to those of the element. */
  readonly adopt: (styles: readonly CSSResultOrNative[]) => void;
  /** Draws the page shown again. */
  readonly redraw: () => void;
}

/** The pages of a candidate whose code is accepted. */
export class EnteredPages {
  readonly #holder: Holder;

  /** The player, once it has loaded. */
  #player: PlayerModule | undefined;

  /** The player's own locale of each language of the pages, once loaded. */
  readonly #playerLocales = new Map<Language, PlayerLocale>();

  /** The strings the player is given, in the language of the pages. */
  #playerLocale: PlayerLocale | undefined;

  /** The page and the document of a score report, once loaded. */
  #report: ReportDocument | undefined;

  constructor(holder: Holder) {
    this.#holder = holder;
    holder.adopt(STYLES);
  }

  /** Loads the player, with its words in `language`. */
  async loadPlayer(language: Language): Promise<void> {
    [this.#player] = await Promise.all([
      import("@provatia/player"),
      this.#loadPlayerLocale(language),
    ]);
  }

  /** Loads the page and the document of a score report, with their styles. */
  async loadReport(): Promise<void> {
    this.#report = await import("../report-document.ts");
    this.#holder.adopt([...STYLES, this.#report.STYLES]);
  }

  /**
   * Loads the device check, with the player's words in `language` for its
   * control of the volume, for the waiting or start page of an examination
   * that asks for one, so that the candidates of the others do without it.
   */
  async prepare(view: View, language: Language): Promise<void> {
    if (
      (view.page === "waiting" || view.page === "start") &&
      view.entry.device_check !== "none"
    ) {
      await Promise.all([
        import("../device-check.ts"),
        this.#loadPlayerLocale(language),
      ]);
    }
  }

  /**
   * Drops the highlights, the notes, and the answers this device holds of an
   * attempt that continues on another (specs/player/attempt-controller
   * "Highlights and notes leave the device" and "Responses leave a browser
   * the attempt has left"). A highlight the device cannot remove is removed
   * with the next attempt opened here.
   */
  forget(): void {
    void this.#player?.forgetHighlights().catch(() => undefined);
    void this.#player?.forgetHeldResponses().catch(() => undefined);
  }

  /** Has the recordings of the tab's next candidate start at the whole volume. */
  forgetVolume(): void {
    forgetVolume();
  }

  /** The title of the page `view`, with who holds the examination. */
  title(view: EnteredView, { language, strings }: Locale): string {
    const title =
      view.page === "report"
        ? (this.#report?.reportTitle(language) ?? "")
        : titleOf(strings, view);
    return `${title} – ${this.#holder.flow.organization ?? strings.product}`;
  }

  /** The page `view`, in `locale`. */
  page(
    view: EnteredView,
    locale: Locale,
  ): TemplateResult | typeof nothing | undefined {
    const { flow } = this.#holder;
    const { strings } = locale;
    const actions: ResultActions = {
      onReview: (attempt) => {
        void flow.review(attempt);
      },
      onReport: (number) => {
        void flow.openReport(number);
      },
    };
    switch (view.page) {
      case "waiting":
        return html`<main>${waitingPage(locale, view, actions)}</main>`;
      case "start":
        return html`<main>
          ${startPage(
            locale,
            view,
            (startCode) => {
              void flow.startAttempt(startCode);
            },
            actions,
            this.#playerLocales.get(locale.language),
          )}
        </main>`;
      case "attempt":
        return attemptPage(
          strings.attempt,
          this.#playerOf(locale, view.access, () => {
            void flow.retake();
          }),
        );
      case "serviceSuspended": {
        const { title, explanation } = strings.serviceSuspended;
        return html`<main>
          ${messagePage(title, [explanation], {
            label: strings.entry.retry,
            onPress: () => {
              void flow.retry();
            },
          })}
        </main>`;
      }
      case "end":
        return html`<main>
          ${endPage(
            locale,
            view,
            {
              onReview: actions.onReview,
              onChoose: (chosen) => {
                void flow.choose(chosen);
              },
            },
            flow.organization,
          )}
        </main>`;
      case "result":
        return html`<main>
          ${resultPage(locale, view, actions, flow.organization)}
        </main>`;
      case "review":
        return reviewPage(
          strings.review,
          this.#playerOf(locale, view.access, () => {
            void flow.review(view.access.attempt);
          }),
          () => {
            void flow.showResults();
          },
        );
      case "report":
        return html`<main class="report">
          ${this.#report?.reportPage(
            locale,
            view,
            strings.review.toResult,
            () => {
              void flow.showResults();
            },
          )}
        </main>`;
    }
  }

  /** Loads the player's own locale in `language`. */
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
          this.#holder.redraw();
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

  /**
   * The player of the attempt `access` gives, or of its review; `onRefused`
   * is called when the kernel refuses its candidate session token.
   */
  #playerOf(
    locale: Locale,
    access: AttemptAccess,
    onRefused: () => void,
  ): TemplateResult | typeof nothing {
    const player = this.#player;
    const strings = this.#stringsOf(locale);
    return player === undefined || strings === undefined
      ? nothing
      : playerOf(player, strings, access, {
          onCompleted: (change, allSaved) => {
            void this.#holder.flow.complete(change, allSaved);
          },
          onRefused,
        });
  }
}
