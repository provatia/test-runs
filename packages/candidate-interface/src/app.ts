/**
 * The candidate interface: the pages `CandidateFlow` leads a candidate
 * through, the attempt in the complete player among them, in the language
 * `specs/platform/candidate-interface` "Language of the candidate pages"
 * decides.
 */
import { whenShownAfter } from "@provatia/platform-client";
import { BUTTON } from "@provatia/tokens/parts/button";
import { FIELD } from "@provatia/tokens/parts/field";
import { FOCUS } from "@provatia/tokens/parts/focus";
import { NOTICE } from "@provatia/tokens/parts/notice";
import { PAGE } from "@provatia/tokens/parts/page";
import { SELECT } from "@provatia/tokens/parts/select";
import type { EnteredPages, EnteredView } from "./accepted-code/drawing.ts";
import {
  adoptStyles,
  css,
  html,
  LitElement,
  nothing,
  type PropertyValues,
} from "lit";

import {
  attemptAccess,
  choice,
  choose,
  enter,
  follow,
  report,
  results,
  reviewAccess,
  start,
} from "./api.ts";
import { COLUMN } from "./column.ts";
import { CandidateFlow, ENTRY_TOKEN_KEY, type View } from "./flow.ts";
import {
  chosenLanguage,
  keepLanguage,
  LANGUAGE_STYLES,
  languageChoice,
} from "./language.ts";
import type { FirstStrings, Language, Locale } from "./locales/locale.ts";
import { LOCALES } from "./locales/load.ts";
import { entryPage, messagePage } from "./pages.ts";
import { tabStorage } from "./tab-storage.ts";
import { UNSEEN } from "./unseen.ts";

/** The pages of a candidate whose code is accepted, and their locale. */
interface Entered {
  readonly pages: EnteredPages;
  readonly locale: Locale;
}

/** The steps of a candidate whose code is accepted. */
type EnteredFlow = typeof import("./accepted-code/flow.ts");

/** The pages {@link Entered} shows. */
const ENTERED_PAGES: Readonly<Record<EnteredView["page"], true>> = {
  attempt: true,
  end: true,
  report: true,
  result: true,
  review: true,
  serviceSuspended: true,
  start: true,
  waiting: true,
};

/** Whether `view` is a page of a candidate whose code is accepted. */
function isEntered(view: View): view is EnteredView {
  return view.page in ENTERED_PAGES;
}

/**
 * The pages that offer no choice of their language: one that is loading, and
 * those that show the player, which the page before them offers it for.
 */
const WITHOUT_LANGUAGE_CHOICE: ReadonlySet<View["page"]> = new Set([
  "attempt",
  "reading",
  "review",
]);

/**
 * The locale of the first load in each language: the strings of its own
 * pages, in one language alone.
 */
const FIRST_LOCALES: Readonly<
  Record<Language, () => Promise<Locale<FirstStrings>>>
> = {
  en: async () => (await import("./locales/first/english.ts")).ENGLISH,
  id: async () => (await import("./locales/first/indonesian.ts")).INDONESIAN,
};

/** The candidate interface. */
class ProvatiaCandidate extends LitElement {
  static override properties = {
    view: { state: true },
  };

  // A page does one thing, and every page begins at one height.
  static override styles = [
    PAGE,
    FOCUS,
    BUTTON,
    FIELD,
    SELECT,
    NOTICE,
    COLUMN,
    UNSEEN,
    LANGUAGE_STYLES,
    css`
      :host {
        display: flex;
        flex-direction: column;
        min-height: 100%;
      }
      main {
        display: grid;
        flex: 1;
        align-content: start;
        justify-items: start;
        gap: var(--provatia-semantic-space-gap-large);
        padding-block: var(--provatia-semantic-space-gap-section);
        animation: arrival var(--provatia-semantic-motion-duration-arrival)
          var(--provatia-semantic-motion-easing-standard);
      }
      @keyframes arrival {
        from {
          opacity: 0;
        }
      }
      /* Told once it has lasted, as most answers are there before. */
      .late {
        animation: arrival var(--provatia-semantic-motion-duration-arrival)
          calc(5 * var(--provatia-semantic-motion-duration-arrival)) both;
      }
      .wordmark {
        height: var(--provatia-semantic-size-icon);
      }
      form,
      .explanation {
        display: grid;
        justify-items: start;
        width: 100%;
        gap: var(--provatia-semantic-space-gap-medium);
      }
      .provatia-field {
        width: 100%;
      }
      .code {
        min-block-size: calc(1.4 * var(--provatia-semantic-size-target));
        font-size: var(--provatia-semantic-font-size-question);
        font-weight: var(--provatia-semantic-font-weight-strong);
        text-align: center;
        text-transform: uppercase;
      }
      .beside {
        color: var(--provatia-semantic-color-text-muted);
      }
    `,
  ];

  /** The page shown. */
  declare view: View;

  /**
   * The locale of the interface strings, chosen anew with each entry, from
   * when the first has loaded; nothing is shown before.
   */
  #locale!: Locale<FirstStrings>;

  /** The language of the page last asked for. */
  #language: Language = "en";

  /** Where the tab keeps the entry token and the language chosen. */
  readonly #storage = tabStorage();

  /**
   * Whether the page is shown again in the language just chosen, which
   * leaves the focus on the choice (WCAG 2.2, success criterion 3.2.2).
   */
  #isLanguageChosen = false;

  /** The locales loaded, by language. */
  readonly #locales = new Map<Language, Locale<FirstStrings>>();

  /** The page last asked for, which is shown once what it needs has loaded. */
  #asked: View;

  /** Counts the pages asked for, so that a later one is not replaced. */
  #shown = 0;

  /** The way of the candidate, from when the element joins the document. */
  #flow: CandidateFlow | undefined;

  /** The pages of a candidate whose code is accepted, once asked for. */
  #enteredPages: Promise<EnteredPages> | undefined;

  /** The steps that lead to those pages, once asked for. */
  #enteredFlow: Promise<EnteredFlow> | undefined;

  /** The locale of every page in each language, once asked for. */
  readonly #enteredLocales = new Map<Language, Promise<Locale>>();

  /** Those pages and their locale, as last shown. */
  #entered: Entered | undefined;

  /**
   * Whether code or strings that the pages load later did not load when
   * they were last asked for.
   */
  #isCodeMissing = false;

  /** What the heading of the page shown and its description say. */
  #words = "";

  /**
   * The access code the page was last opened with, after the `#` of its
   * address, which the browser sends to no server; an empty text for none.
   */
  #openedWith = "";

  constructor() {
    super();
    this.view = { page: "reading" };
    this.#asked = this.view;
  }

  override connectedCallback(): void {
    super.connectedCallback();
    const flow: CandidateFlow = new CandidateFlow({
      endpoints: {
        attemptAccess,
        choice,
        choose,
        enter,
        follow,
        report,
        results,
        reviewAccess,
        start,
      },
      loadPlayer: () =>
        this.#loadLater(({ pages }) => pages.loadPlayer(this.#language)),
      loadReport: () => this.#loadLater(({ pages }) => pages.loadReport()),
      loadEntered: () => this.#loadEnteredFlow(),
      schedule: whenShownAfter,
      storage: this.#storage,
      show: (view, interfaceLanguages) => {
        if (view.page === "elsewhere") {
          this.#entered?.pages.forget();
        } else if (view.page === "entry") {
          this.#entered?.pages.forgetVolume();
        }
        void this.#show(view, this.#chosenLanguage(interfaceLanguages));
      },
    });
    this.#flow = flow;
    void this.#show(this.view, this.#chosenLanguage([]));
    // The flow shows a page for each answer and each failure, and none of
    // its operations, here and below, rejects.
    void flow.start(this.#takeCode());
    addEventListener("hashchange", this.#onAddress);
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    removeEventListener("hashchange", this.#onAddress);
    this.#flow?.stop();
  }

  protected override updated(changed: PropertyValues<this>): void {
    if (this.#locales.size === 0) {
      return;
    }
    // A new page takes the focus to its heading, which a screen reader then
    // reads, as it reads a page that loads; and the entry page to its field,
    // with a code that was not taken selected, to be typed again.
    const before = changed.get("view");
    const { view } = this;
    // A heading the focus moves to is read with its description.
    let isHeadingFocused = false;
    if (this.#isLanguageChosen) {
      // The focus stays on the choice.
      this.#isLanguageChosen = false;
    } else if (view.page === "entry" && !view.isEntering) {
      const field = this.renderRoot.querySelector<HTMLInputElement>("#code");
      field?.focus();
      if (view.refusal?.reason === "unknownCode") {
        field?.select();
      }
    } else if (
      view.page === "start" &&
      before?.page === "start" &&
      before.isStarting &&
      (view.refusal === "startCodeWrong" ||
        view.refusal === "startCodeNotReleased")
    ) {
      // A start code refused is selected, to be typed again.
      const field =
        this.renderRoot.querySelector<HTMLInputElement>("#start-code");
      field?.focus();
      field?.select();
    } else if (
      before !== undefined &&
      (before.page !== view.page ||
        (before.page === "end" &&
          before.choice !== undefined &&
          !("choice" in view)))
    ) {
      // The heading of a new page, and of the end page once a choice is made,
      // whose controls are gone.
      this.renderRoot.querySelector<HTMLElement>("h1")?.focus();
      isHeadingFocused = true;
    }
    // What the heading and its description say once they were read, as the
    // end of an attempt that the close turns out to have ended, is said in
    // the status region.
    const words = this.#headingWords();
    const status = this.renderRoot.querySelector("#changed");
    if (status !== null && words !== this.#words) {
      status.textContent =
        before?.page === view.page && !isHeadingFocused ? words : "";
    }
    this.#words = words;
    document.documentElement.lang = this.#locale.language;
    document.title = this.#title();
  }

  /**
   * The language the candidate chose, otherwise the first of
   * `interfaceLanguages`, those their PNP document asks for, that has a
   * locale, otherwise of the browser's languages, otherwise English.
   */
  #chosenLanguage(interfaceLanguages: readonly string[]): Language {
    return chosenLanguage(this.#storage, [
      ...interfaceLanguages,
      ...navigator.languages,
    ]);
  }

  /** Shows the pages in `chosen`, one of theirs, while the tab is open. */
  readonly #choose = (chosen: Language): void => {
    keepLanguage(this.#storage, chosen);
    void this.#show(this.#asked, chosen, true);
  };

  /**
   * Shows `view` in `language`, which the candidate chose where `isChosen`,
   * once its locale has loaded, unless another page was asked for meanwhile.
   */
  async #show(view: View, language: Language, isChosen = false): Promise<void> {
    const shown = ++this.#shown;
    this.#asked = view;
    this.#language = language;
    let entered: Entered | undefined;
    if (isEntered(view)) {
      const asked = view;
      const isLoaded = await this.#loadLater(async (loaded) => {
        await loaded.pages.prepare(asked, language);
        entered = loaded;
      }, language);
      if (!isLoaded) {
        view = { page: "unanswered" };
      }
    }
    let locale = entered?.locale ?? this.#locales.get(language);
    if (locale === undefined) {
      try {
        locale = await FIRST_LOCALES[language]();
      } catch {
        // A locale that does not load leaves the strings of the page before,
        // and the first page waits for a reload; why is in the console.
        locale = this.#locales.size === 0 ? undefined : this.#locale;
      }
    }
    if (shown !== this.#shown || locale === undefined) {
      return;
    }
    this.#locales.set(locale.language, locale);
    this.#locale = locale;
    this.#entered = entered ?? this.#entered;
    this.#isLanguageChosen = isChosen && view === this.view;
    this.view = view;
    this.requestUpdate();
    if (view.page !== "entry") {
      // The entry page, shown again, may be for another candidate.
      this.#openedWith = "";
    }
  }

  /**
   * Enters with a code opened in a tab that shows a page already, which the
   * browser does not load again for it, unless the tab still has an entry.
   */
  readonly #onAddress = (): void => {
    const accessCode = this.#takeCode();
    if (accessCode !== "" && this.#storage.getItem(ENTRY_TOKEN_KEY) === null) {
      void this.#flow?.enter(accessCode);
    }
  };

  /**
   * Takes the access code out of the address, which neither it nor the
   * history of the tab keeps.
   */
  #takeCode(): string {
    this.#openedWith = location.hash.slice(1);
    if (this.#openedWith !== "") {
      history.replaceState(null, "", location.pathname);
    }
    return this.#openedWith;
  }

  /**
   * Loads the pages of a candidate whose code is accepted, once, and their
   * locale in `language`; rejects where they do not load.
   */
  async #loadEntered(language: Language): Promise<Entered> {
    const flow = this.#flow;
    if (flow === undefined) {
      throw new Error("the element is in no document");
    }
    this.#enteredPages ??= import("./accepted-code/drawing.ts").then(
      ({ EnteredPages }) =>
        new EnteredPages({
          flow,
          adopt: (styles) => {
            adoptStyles(this.renderRoot as ShadowRoot, [
              ...ProvatiaCandidate.elementStyles,
              ...styles,
            ]);
          },
          redraw: () => {
            this.requestUpdate();
          },
        }),
    );
    let locale = this.#enteredLocales.get(language);
    if (locale === undefined) {
      locale = LOCALES[language]();
      this.#enteredLocales.set(language, locale);
    }
    const [pages, loaded] = await Promise.all([this.#enteredPages, locale]);
    return { pages, locale: loaded };
  }

  /**
   * Has `load` load what the pages of an accepted code need, once they have
   * loaded; answers whether both have. Why a file did not load is in the
   * browser's console, and the page loaded again asks for it again.
   */
  async #loadLater(
    load: (entered: Entered) => Promise<void>,
    language = this.#language,
  ): Promise<boolean> {
    try {
      await load(await this.#loadEntered(language));
      this.#isCodeMissing = false;
    } catch {
      this.#isCodeMissing = true;
    }
    return !this.#isCodeMissing;
  }

  /**
   * Loads the steps of a candidate whose code is accepted, once, and the
   * pages they lead to beside them; answers the steps, or `undefined` where
   * they did not load. A code typed starts the load, so that both arrive
   * with the answer to it.
   */
  async #loadEnteredFlow(): Promise<EnteredFlow | undefined> {
    // `#show` says so where the pages do not load.
    void this.#loadEntered(this.#language).catch(() => undefined);
    this.#enteredFlow ??= import("./accepted-code/flow.ts");
    try {
      return await this.#enteredFlow;
    } catch {
      this.#isCodeMissing = true;
      return undefined;
    }
  }

  /**
   * Asks again for what was not answered for. Code that did not load is
   * asked for by the page loaded again, whose entry token the tab keeps:
   * the files a page names are gone once a later release is served.
   */
  #retry(): void {
    if (this.#isCodeMissing) {
      window.location.reload();
    } else {
      void this.#flow?.retry();
    }
  }

  /** What the heading of the page shown says, and its description. */
  #headingWords(): string {
    const heading = this.renderRoot.querySelector("h1");
    const description = heading?.getAttribute("aria-describedby");
    return [
      heading,
      description == null
        ? null
        : this.renderRoot.querySelector(`#${description}`),
    ]
      .map((element) => element?.textContent.replace(/\s+/g, " ").trim())
      .filter((text) => text !== undefined && text !== "")
      .join(" ");
  }

  /** The title of the page shown. */
  #title(): string {
    const { strings } = this.#locale;
    const { view } = this;
    if (isEntered(view)) {
      // `#show` shows none of these pages before they have loaded.
      const entered = this.#entered;
      return entered?.pages.title(view, entered.locale) ?? "";
    }
    const { title } = strings[view.page === "reading" ? "entry" : view.page];
    return `${title} – ${strings.product}`;
  }

  /** A message with the control that leads back to the entry page. */
  #mayEnterAgain(title: string, explanation: string) {
    return html`<main>
      ${messagePage(title, [explanation], {
        label: this.#locale.strings.toEntry,
        onPress: () => {
          this.#flow?.ask();
        },
      })}
    </main>`;
  }

  /** The page shown. */
  #page() {
    const { strings } = this.#locale;
    const { view } = this;
    if (isEntered(view)) {
      return this.#entered?.pages.page(view, this.#entered.locale);
    }
    switch (view.page) {
      case "reading":
        return html`<main>
          <p class="beside late" role="status">${strings.reading}</p>
        </main>`;
      case "entry":
        return html`<main>
          ${entryPage(this.#locale, view, this.#openedWith, (typed) => {
            void this.#loadEnteredFlow();
            void this.#flow?.enter(typed);
          })}
        </main>`;
      case "admissionOver":
      case "refused":
      case "waitingElsewhere":
        return this.#mayEnterAgain(
          strings[view.page].title,
          strings[view.page].explanation,
        );
      case "closed":
        return this.#mayEnterAgain(
          strings.closed.title,
          view.candidatesRead === "nothing"
            ? strings.closed.notShown
            : strings.closed.notReleased,
        );
      case "unanswered":
        return html`<main>
          ${messagePage(
            strings.unanswered.title,
            [strings.unanswered.explanation],
            {
              label: strings.entry.retry,
              onPress: () => {
                this.#retry();
              },
            },
          )}
        </main>`;
      default: {
        const { title, explanation } = strings[view.page];
        return html`<main>${messagePage(title, [explanation])}</main>`;
      }
    }
  }

  /** The choice of the language of the page shown, where it offers one. */
  #languageChoice() {
    return WITHOUT_LANGUAGE_CHOICE.has(this.view.page)
      ? nothing
      : languageChoice(this.#locale, this.#choose);
  }

  protected override render() {
    if (this.#locales.size === 0) {
      return nothing;
    }
    // The status region stays from page to page, so that what it is given
    // is said.
    return html`${this.#languageChoice()} ${this.#page()}
      <p class="unseen" id="changed" role="status"></p>`;
  }
}

customElements.define("provatia-candidate", ProvatiaCandidate);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-candidate": ProvatiaCandidate;
  }
}
