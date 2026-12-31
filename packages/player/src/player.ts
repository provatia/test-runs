import {
  asError,
  AttemptController,
  ControllerClosedError,
  type ItemKey,
  ItemNotOnScreenError,
  type Move,
  type ResponseId,
  type Snapshot,
  UnsentResponseError,
} from "@provatia/attempt-controller";
import {
  type ActiveSupports,
  CheckAnswersEvent,
  defaultRegistry,
  deliveryEndAhead,
  EndTestEvent,
  FlagItemEvent,
  initialSupports,
  loadLaterComponents,
  loadLocale,
  type Locale,
  type LostComment,
  MediaPlayedEvent,
  type MinimumTimeHold,
  NavigateEvent,
  NO_SUPPORTS,
  numbersOf,
  type ProvatiaComment,
  ProvatiaItem,
  type QuestionNumbers,
  type Registry,
  RenderingFailedEvent,
  ResponseChangedEvent,
  ResponseDelayedEvent,
  ResponseKeptEvent,
  RetrieveFileEvent,
  SaveCommentEvent,
  shippedLanguage,
  SubmitItemEvent,
} from "@provatia/player-components";
import {
  DOUBLE_CLICK_MILLISECONDS,
  ignorePresses,
} from "@provatia/tokens/presses";
import { html, LitElement, nothing, type PropertyValues } from "lit";
import { cache } from "lit/directives/cache.js";
import { keyed } from "lit/directives/keyed.js";
import { repeat } from "lit/directives/repeat.js";

import {
  answeredItems,
  asksForAnswer,
  chosenLabels,
  isAllSaved,
  isHandedIn,
  isPassedOver,
  isUnanswered,
  questionsAnswered,
  saveState,
} from "./answers.js";
import { applyTokens } from "./design-tokens.js";
import {
  AttemptCompletedEvent,
  AttemptLoadedEvent,
  PlayerFailedEvent,
  PositionChangedEvent,
} from "./events.js";
import { KeptWithAttempt } from "./kept.js";
import { PLAYER_STYLES } from "./player-styles.js";
import {
  isBrokenConstraint,
  isHeldBack,
  isLateInput,
  isRefusal,
  secondsUntilAllowed,
} from "./refusals.js";
import type { CandidateSupports } from "./supports.js";

/**
 * The last seconds of a time limit, or until the delivery's end, in each of
 * which the player has the responses the candidate is giving reported: the
 * time for which a component may delay its report, after which the kernel
 * takes none.
 */
const LAST_SECONDS = 5;

/**
 * How long an attempt is being opened before the candidate is told: 1
 * second, up to which a wait needs no word (Jakob Nielsen, *Usability
 * Engineering*, 1993, chapter 5).
 */
const QUICK_MILLISECONDS = 1_000;

/** How long the candidate waits for a stage before they are told whom to tell. */
const LATE_STAGE_MILLISECONDS = 60_000;

/** How long after code that the candidate waits for did not load it is asked for again. */
const AGAIN_MILLISECONDS = 5_000;

/**
 * What a PNP document assigns that changes no question, and so has no toggle:
 * the language of the interface, and the time, which the kernel gives.
 */
const UNSEEN_SUPPORTS: ReadonlySet<string> = new Set([
  "language-of-interface",
  "additional-testing-time",
]);

/** A comment that the kernel has neither saved nor refused. */
interface UnsavedComment {
  readonly comment: string;
  /** What the kernel had before it, or was sent since, as the page knows. */
  readonly before: readonly string[];
}

/** The comments not saved, by their items. */
type UnsavedComments = Map<ItemKey, UnsavedComment>;

/**
 * What the attempt that a player of this page closed last, before its end, has
 * nowhere but here. The next player of the attempt goes on with it, as this one
 * does once it is given a new candidate session token.
 */
let leftBehind:
  | {
      readonly controller: AttemptController;
      readonly comments: UnsavedComments;
    }
  | undefined;

/** What an attempt that ended out of sight of its page leaves to be told. */
export interface AttemptLeft {
  /** Whether the kernel has every answer. */
  readonly allSaved: boolean;
  /**
   * The questions whose last change the kernel may not have, each by its
   * numbers or its title, `undefined` where the candidate does not know it.
   */
  readonly unconfirmed: readonly (QuestionNumbers | string | undefined)[];
}

/**
 * The complete player: runs the attempt a candidate session token is for,
 * from the kernel at `base-url`, in any web page, assembled from the
 * public components of `@provatia/player-components` and the controller of
 * `@provatia/attempt-controller`. Each region is a named slot and a part;
 * content is rendered by `registry`, and the strings come from `locale`. The
 * player guide, `docs/player.md`, gives the regions, the states of the attempt,
 * and what a page does on each event.
 *
 * @example
 * ```ts
 * import "@provatia/player";
 *
 * const player = document.createElement("provatia-player");
 * player.setAttribute("base-url", "https://kernel.example");
 * player.setAttribute("token", "ten_06hzp1s2bq4m9c7xk3d5r8tvwa_<64 hexadecimal digits>");
 * const header = document.createElement("header");
 * header.slot = "header";
 * header.textContent = "Mathematics, paper 1";
 * player.append(header);
 * document.body.append(player);
 * ```
 */
export class ProvatiaPlayer extends LitElement {
  static override properties = {
    baseUrl: { attribute: "base-url" },
    token: {},
    language: {},
    locale: { attribute: false },
    registry: { attribute: false },
  };

  static override styles = PLAYER_STYLES;

  declare baseUrl: string | undefined;

  declare token: string | undefined;

  /**
   * The language the host names for the player's words, a BCP 47 tag, if
   * any: the player shows its shipped locale in it, else that of the first
   * language of the PNP document it ships, else that of the browser's.
   */
  declare language: string | undefined;

  /** The locale the host supplies, if any, over `language`. */
  declare locale: Locale | undefined;

  /**
   * The renderers of the content the player shows, those of
   * `defaultRegistry` unless the host gives a registry of its own.
   */
  declare registry: Registry;

  /** The shipped locales loaded, by language. */
  readonly #shipped = new Map<string, Locale>();
  /** The loading of each shipped locale asked for, by language. */
  readonly #loading = new Map<string, Promise<void>>();
  /** The locale the player shows, once one is loaded. */
  #shown: Locale | undefined;
  /** Aborted to close the attempt, open or still being opened. */
  #closing = new AbortController();
  #controller: AttemptController | undefined;
  #unsubscribe: (() => void) | undefined;
  #snapshot: Snapshot | undefined;
  /**
   * Whether the attempt is being opened: `slow` once the candidate has waited
   * long enough for it to be told.
   */
  #opening: "quick" | "slow" | undefined;
  /** Counts how long the candidate has waited for a stage, while they do. */
  #stageWait: ReturnType<typeof setTimeout> | undefined;
  #isStageLate = false;
  /** The navigation operation asked for that is in progress, if any. */
  #asked: "move" | "end" | "submission" | undefined;
  /** When the candidate last asked for one, by the page's clock. */
  #askedAt = -Infinity;
  /** Whether the kernel refused to go on until the item on screen is answered. */
  #isHeld = false;
  /** What the kernel refused last as a minimum time had not passed, if anything. */
  #minimumTimeHold: MinimumTimeHold | undefined;
  /** What the page that takes the place of the question comes before, if one does. */
  #checking: "move" | "end" | undefined;
  /** The page asked for last that has not been shown yet, if any. */
  #checkAsked: symbol | undefined;
  /**
   * The item at which the candidate is told that they cannot come back: the
   * first of a part navigated in linear mode, and the one such a part is
   * opened at, as after a reload.
   */
  #toldOneWay: ItemKey | undefined;
  /** What the device keeps with the attempt. */
  #kept: KeptWithAttempt | undefined;
  /** The items the candidate flagged, which the device keeps. */
  #flagged: readonly ItemKey[] = [];
  /** Whether the attempt was completed while the player showed it. */
  #hasEnded = false;
  /** Whether the host is still to be told so. */
  #isEnding = false;
  /**
   * Whether an answer was lost with the item the kernel took away, as a file
   * still being read then, or the last of a comment.
   */
  #hasLost = false;
  /**
   * The item whose renderer the player shows, which the responses and the
   * plays its interactions report are given for when the renderer names no
   * item, as a host's renderer in the slot `item` may not.
   */
  #shownItem: ItemKey | undefined;
  /** The item last on screen, which the host has been told of. */
  #position: ItemKey | undefined;
  /**
   * Whether the candidate is on a break, or has not asked for the question
   * since one that ended without them, at its limit or by a client, a pause
   * that came meanwhile included: the question stays drawn, and hidden, so
   * that a recording goes on from where it stood.
   */
  #isAway = false;
  /** Whether the candidate has asked to return from the break. */
  #isReturning = false;
  /**
   * Whether the screen has no room for the tools and the time on one line. The
   * order they are read and focused in is then the other, as they are seen.
   */
  readonly #narrow = matchMedia("(width < 48rem)");
  /** The supports that the document of the attempt turns on. */
  #given: ActiveSupports = NO_SUPPORTS;
  /**
   * What the candidate makes of them, once its code has loaded, which only an
   * attempt that has supports asks for.
   */
  #supports: CandidateSupports | undefined;
  /** Whether the bars are kept from hiding the question, by code of its own. */
  #hasBars = false;
  /**
   * Whether the kernel refused the comment the candidate last asked to
   * save on the item on screen.
   */
  #isCommentRefused = false;
  /** How often the candidate submitted an item that then stayed on screen. */
  #submissions = 0;
  /** The interaction the item was last submitted through, if through one. */
  #submittedThrough: ResponseId | undefined;
  /** The item whose answer as it stands the candidate has had checked. */
  #checked: ItemKey | undefined;
  /** The item whose answer the candidate changed while it was checked. */
  #checkedBefore: ItemKey | undefined;
  /** How many comments the candidate asked to save are not saved. */
  #unsavedComments = 0;
  /** What they say, for whoever opens the attempt next. */
  #comments: UnsavedComments = new Map();
  /** The items left with an answer that was not given to the kernel. */
  #lostAnswers: readonly ItemKey[] = [];
  /** The comments that were not saved, but for one that its field tells of. */
  #lostComments: readonly LostComment[] = [];
  /**
   * The interactions of the item on screen that delay the report of a
   * change, as a field of text does while the candidate types: the response
   * is then neither held by the controller nor saved.
   */
  readonly #delaying = new Set<EventTarget | undefined>();
  /** The last of the `LAST_SECONDS` in which it had the responses reported. */
  #readAt: number | undefined;
  /**
   * The item that kept the candidate, to read that the answer it shows is not
   * saved, until they change that answer.
   */
  #keptAt: ItemKey | undefined;
  /**
   * Whether the attempt has a schedule of test parts to tell of, from the
   * first snapshot that names one: `<provatia-part-schedule>` is shown, and
   * its definition loaded, only then.
   */
  #hasSchedule = false;
  /**
   * The names of the slots the host has assigned elements to, which show
   * a region whose built-in content is empty without them: the header, the
   * toolbar, and the footer.
   */
  #filled: ReadonlySet<string> = new Set();

  constructor() {
    super();
    this.baseUrl = undefined;
    this.token = undefined;
    this.language = undefined;
    this.locale = undefined;
    this.registry = defaultRegistry;
    this.addEventListener(ResponseDelayedEvent.type, (event) => {
      this.#delaying.add(event.composedPath()[0]);
      this.#keptAt = undefined;
      this.#forgetCheck();
      this.#delayNoted();
    });
    this.addEventListener(ResponseKeptEvent.type, this.#noteReported);
    this.addEventListener(ResponseChangedEvent.type, (event) => {
      this.#respond(event);
    });
    this.addEventListener(MediaPlayedEvent.type, (event) => {
      const item = event.item ?? this.#shownItem;
      if (item === undefined) {
        return;
      }
      this.#controller?.play(item, event.identifier).catch((error: unknown) => {
        if (!isLateInput(error)) {
          this.#fail(error);
        }
      });
    });
    this.addEventListener(RetrieveFileEvent.type, (event) => {
      event.bytes = this.#controller?.file(event.file);
    });
    this.addEventListener(NavigateEvent.type, ({ move }) => {
      // Neither rejects: #navigate handles the operation's failures.
      void (move.move === "item" && move.item === this.#snapshot?.item?.item
        ? this.#showItem()
        : this.#navigate("move", (controller) =>
            move.move === "next" &&
            this.#checking === undefined &&
            isPassedOver(controller.snapshot)
              ? // Not offered where an interaction would then refuse it.
                this.#submit(
                  controller,
                  this.#itemRenderer() ?? undefined,
                  () => this.#check("move"),
                )
              : this.#move(controller, this.#itemRenderer() ?? undefined, move),
          ));
    });
    this.addEventListener(CheckAnswersEvent.type, () => {
      // It waits for the interactions and the page alone, and never rejects.
      void this.#check("end");
    });
    this.addEventListener(FlagItemEvent.type, ({ item, isFlagged }) => {
      this.#flagged = [
        ...this.#flagged.filter((flagged) => flagged !== item),
        ...(isFlagged ? [item] : []),
      ];
      this.#kept?.write("flags", this.#flagged);
      this.requestUpdate();
    });
    for (const type of [
      "provatia-highlight-text",
      "provatia-change-highlight",
    ] as const) {
      this.addEventListener(type, (event) => {
        this.#controller
          ?.highlights()
          .then((highlighting) => {
            if ("region" in event) {
              highlighting.highlight(
                event.region,
                event.start,
                event.end,
                event.text,
              );
            } else if (event.note === undefined) {
              highlighting.removeHighlight(event.id);
            } else {
              highlighting.writeNote(event.id, event.note);
            }
          })
          .catch((error: unknown) => {
            this.#fail(error);
          });
      });
    }
    this.addEventListener(SubmitItemEvent.type, (event) => {
      // The QTI 3.0.1 information model, section 2.8.2: in simultaneous
      // mode "response processing cannot take place until the
      // qti-test-part is complete", and the kernel refuses a submission.
      if (this.#controller?.snapshot.item?.submission_mode !== "individual") {
        return;
      }
      const path = event.composedPath();
      const item = path.find((target) => target instanceof ProvatiaItem);
      const isCheck =
        path[0] === this.renderRoot.querySelector("provatia-submission");
      // #navigate handles the operation's failures.
      void this.#navigate("submission", (controller) => {
        if (isCheck && isUnanswered(controller.snapshot)) {
          // A press by mistake would use up a try, and maybe the only one.
          this.#isHeld = true;
          return this.#showItem();
        }
        return this.#submit(controller, item, async () => {
          const isUpToDate = await controller.submit(event.interaction);
          this.#submissions += 1;
          this.#submittedThrough = event.interaction;
          if (isCheck) {
            const checked = controller.snapshot.item?.item;
            this.#checked = isUpToDate ? checked : undefined;
            this.#checkedBefore = isUpToDate ? undefined : checked;
          }
          this.requestUpdate();
          await this.#focusSubmitted();
        });
      });
    });
    this.addEventListener("provatia-take-break", ({ isWanted }) => {
      if (isWanted) {
        // It handles the failures of what it asks for.
        void this.#takeBreak();
      } else {
        this.#controller?.takeBreakBack();
      }
    });
    this.addEventListener("provatia-return-from-break", () => {
      // It handles the failures of what it asks for.
      void this.#return();
    });
    this.addEventListener(SaveCommentEvent.type, (event) => {
      this.#isCommentRefused = false;
      this.requestUpdate();
      // #saveComment handles the save's failures.
      void this.#saveComment(this.#shownItem, event.comment);
    });
    this.addEventListener(EndTestEvent.type, () => {
      // #navigate handles the operation's failures. At the last item of a
      // linear part, the move that ends the test submits the item.
      void this.#navigate("end", (controller) => {
        const { item, unsentItems } = controller.snapshot;
        const unsent = unsentItems[0] ?? item?.item;
        const renderer = this.#itemRenderer() ?? undefined;
        return unsent !== undefined && unsent !== item?.item
          ? this.#move(controller, renderer, { move: "item", item: unsent })
          : item?.moves.next_ends_test === true
            ? this.#move(controller, renderer, { move: "next" })
            : this.#leave(controller, () => controller.end());
      });
    });
    this.addEventListener(RenderingFailedEvent.type, (event) => {
      // An answer that cannot be read is not saved, which the page says.
      this.#delayNoted();
      this.#fail(event.error);
    });
  }

  override connectedCallback(): void {
    super.connectedCallback();
    applyTokens(this);
    window.addEventListener("online", this.#reconnect);
    document.addEventListener("visibilitychange", this.#catchUp);
    this.#narrow.addEventListener("change", this.#rearrange);
    // The first update opens the attempt; a player connected again, such
    // as when it is moved to another place in the page, opens it here.
    if (this.hasUpdated) {
      this.#openAttempt();
    }
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    window.removeEventListener("online", this.#reconnect);
    document.removeEventListener("visibilitychange", this.#catchUp);
    this.#narrow.removeEventListener("change", this.#rearrange);
    this.#stop();
  }

  /**
   * Moves the focus to the question on screen once it shows all of its
   * content, unless the candidate goes somewhere else in the player meanwhile:
   * for a host whose page has the focus where the first question comes, which
   * the player leaves there. Resolves once that question is on screen, which may
   * be before it shows all of its content.
   */
  async focusQuestion(): Promise<void> {
    // It is not on screen yet as the player tells of it.
    await this.updateComplete;
    // Not awaited, so that the candidate may go on before all of it is there.
    void this.#arrive();
  }

  /**
   * Has the device forget the attempt, which is over, as the player has told
   * the host, or as the host has learned where the kernel refuses the candidate
   * session token, and says which of its answers the kernel may not have.
   */
  async leaveEnded(): Promise<AttemptLeft> {
    const controller = this.#controller;
    if (controller === undefined) {
      return { allSaved: false, unconfirmed: [] };
    }
    await this.#itemRenderer()?.readResponses();
    const items = await controller.leaveEnded();
    this.#kept?.end();
    const notices = this.renderRoot.querySelector("provatia-notices");
    return {
      allSaved: items.length === 0 && this.#isAllSaved(controller.snapshot),
      unconfirmed: items.map((item) => notices?.placeOf(item)),
    };
  }

  /** Whether an interaction of the item on screen records the candidate. */
  readonly #isRecording = () => this.#itemRenderer()?.isRecording === true;

  /**
   * Whether an interaction of the item on screen, not of the one it is taking
   * the place of, shows an answer that it did not give.
   */
  readonly #hasUnsaved = () =>
    this.#shownItem === this.#snapshot?.item?.item &&
    this.#itemRenderer()?.hasUnsaved === true;

  /** The seconds left now until the first time limit ends. */
  readonly #secondsLeft = () => this.#controller?.secondsLeft ?? Infinity;

  /**
   * Asks the browser to confirm leaving the page: a `beforeunload` event
   * whose default is prevented prompts, once the page has had the
   * candidate's activation (HTML, "Preventing navigation"). It listens
   * only while a response is held and not saved, or its report delayed, as
   * web.dev's "Back/forward cache" recommends of a `beforeunload` listener.
   */
  readonly #confirmLeaving = (event: BeforeUnloadEvent) =>
    event.preventDefault();

  /** Notes that the interaction an event comes from delays no report. */
  readonly #noteReported = (event: Event) => {
    this.#delaying.delete(event.composedPath()[0]);
    this.#delayNoted();
  };

  /**
   * Has what waits for the connection sent as the device is online again, the
   * requests that open the attempt included.
   */
  readonly #reconnect = () => {
    if (this.#opening === undefined) {
      this.#controller?.reconnect();
      this.#loadAgain();
    } else {
      this.#openAttempt();
    }
  };

  /**
   * Has the controller ask where the attempt stands as the page is shown
   * again: the clock that counts the time left may have stood still while the
   * device slept.
   */
  readonly #catchUp = () => {
    if (document.visibilityState === "visible") {
      this.#controller?.reconnect();
    }
  };

  readonly #rearrange = () => this.requestUpdate();

  protected override willUpdate(changed: PropertyValues<this>): void {
    if ((changed.has("baseUrl") || changed.has("token")) && this.isConnected) {
      this.#openAttempt();
    }
    // The words stay those shown, or none, until the locale asked for has
    // loaded, so that nothing is shown in a language that gives way at once.
    const shown = this.#shown;
    this.#shown = this.locale ?? this.#shipped.get(this.#language) ?? shown;
    if (this.#shown !== shown && this.#controller !== undefined) {
      // The page before the end needs its words in the other language too.
      this.#loadLaterParts().catch(() => undefined);
    }
    if (this.locale === undefined && !this.#awaitsLanguage) {
      void this.#loadLocale();
    }
  }

  /**
   * Whether the words to show wait for the attempt being opened: the host
   * names no language, so the PNP document may name one, and the candidate
   * is not yet told that the attempt opens. A page then loads the words of
   * one language before the first item, not the browser's and the PNP
   * document's.
   */
  get #awaitsLanguage(): boolean {
    return !this.language && this.#opening === "quick";
  }

  /**
   * The language of the shipped locale to show: the host's, else the first of
   * the PNP document's that has one, else the first of the browser's
   * preferred languages that has one, else English. Before the PNP document
   * is read, a slow opening is so told in the language the PNP document
   * most likely names, whose words then load once.
   */
  get #language(): string {
    return shippedLanguage([
      ...(this.language ? [this.language] : []),
      ...this.#given.document.interfaceLanguages,
      ...navigator.languages,
    ]);
  }

  /**
   * Loads the shipped locale of the language to show, once, and shows it
   * once loaded. The player shows nothing until it has words to show.
   */
  #loadLocale(): Promise<void> {
    const language = this.#language;
    let loading = this.#loading.get(language);
    if (loading === undefined) {
      loading = this.#loadWhile(
        () => this.isConnected && this.#language === language,
        () => loadLocale([language]),
      ).then((locale) => {
        if (locale === undefined) {
          this.#loading.delete(language);
        } else {
          this.#shipped.set(language, locale);
          this.requestUpdate();
        }
      });
      this.#loading.set(language, loading);
    }
    return loading;
  }

  protected override updated(): void {
    this.#shownItem = this.#snapshot?.item?.item;
  }

  /**
   * Opens the attempt, once the base URL and the candidate session token
   * are both set and not empty, and closes the open attempt while either
   * is not, as when its attribute is removed, which leaves it null.
   */
  #openAttempt(): void {
    if (this.baseUrl && this.token) {
      // #open reports its failure with a PlayerFailedEvent.
      void this.#open(this.baseUrl, this.token);
    } else {
      this.#stop();
    }
  }

  /**
   * Opens the attempt `candidateSessionToken` is for, in place of any open
   * one.
   */
  async #open(baseUrl: string, candidateSessionToken: string): Promise<void> {
    this.#stop();
    const { signal } = this.#closing;
    this.#opening = "quick";
    const telling = setTimeout(() => {
      this.#opening = "slow";
      this.requestUpdate();
    }, QUICK_MILLISECONDS);
    let controller: AttemptController;
    try {
      controller = await AttemptController.open(
        { baseUrl, candidateSessionToken },
        { signal, previous: leftBehind?.controller },
      );
    } catch (error) {
      clearTimeout(telling);
      if (!signal.aborted) {
        this.#opening = undefined;
        this.requestUpdate();
        this.#fail(error, true);
      }
      return;
    }
    if (!signal.aborted) {
      const { snapshot } = controller;
      this.#given = initialSupports(snapshot.supports, snapshot.pnpDocument);
      this.#kept = new KeptWithAttempt(snapshot.attempt);
      if (snapshot.state === "completed") {
        this.#kept.end();
      }
      // The first item waits for the words of the PNP document's language, and
      // for what the candidate made of the supports.
      await Promise.all([
        this.locale ?? this.#loadLocale(),
        this.#loadSupports(snapshot),
      ]);
    }
    clearTimeout(telling);
    if (signal.aborted) {
      return;
    }
    this.#opening = undefined;
    this.#controller = controller;
    this.#flagged = this.#kept?.read("flags") ?? [];
    this.#show(controller.snapshot);
    const before = leftBehind;
    leftBehind = undefined;
    if (before?.controller.snapshot.attempt === controller.snapshot.attempt) {
      const { item: shown, comment: saved = "" } = controller.snapshot;
      for (const [item, unsaved] of before.comments) {
        if (
          item === shown?.item &&
          ![...unsaved.before, unsaved.comment].includes(saved)
        ) {
          // Written elsewhere since, on another device or in another page.
          this.#lostComments = [{ item, isElsewhere: true }];
        } else {
          // It handles the save's failures.
          void this.#saveComment(item, unsaved.comment, unsaved.before);
        }
      }
    }
    // The highlights the device holds, and the parts that no question needs to
    // be shown, load at the frame that first shows the item, as their code is
    // no part of what loads before it. A failure of the highlights is the
    // snapshot's, and the other parts are asked for again.
    void this.updateComplete
      .then(() => this.#itemRenderer()?.updateComplete)
      .catch(() => undefined)
      .then(() => new Promise((shown) => requestAnimationFrame(shown)))
      .then(() =>
        Promise.all([
          controller.highlights(),
          this.#loadLaterParts(),
          this.#supports?.loadLater(),
        ]),
      )
      .catch(() => undefined);
    this.dispatchEvent(
      new AttemptLoadedEvent(
        controller.snapshot.attempt,
        controller.snapshot.item?.item,
      ),
    );
    // A failure the attempt opens with, such as saves on the device the
    // store cannot read, is reported once the attempt is shown.
    if (controller.snapshot.failure !== undefined) {
      this.#fail(controller.snapshot.failure);
    }
    this.#unsubscribe = controller.subscribe((snapshot) => {
      this.#show(snapshot);
    });
  }

  /**
   * Closes the open attempt, once the controller holds what the candidate
   * was typing, and any whose opening is in progress.
   */
  #stop(): void {
    // Text is reported before the call returns; the answer of a portable
    // custom interaction would come too late for the controller.
    void this.#itemRenderer()?.readResponses();
    if (this.#controller !== undefined) {
      this.#takeComment(this.#shownItem);
      leftBehind =
        this.#controller.snapshot.state === "completed"
          ? undefined
          : { controller: this.#controller, comments: this.#comments };
      this.#comments = new Map();
    }
    this.#unsubscribe?.();
    this.#closing.abort();
    this.#closing = new AbortController();
    this.#opening = undefined;
    this.#followStage(false);
    this.#controller = undefined;
    this.#unsubscribe = undefined;
    this.#snapshot = undefined;
    this.#checking = undefined;
    this.#checkAsked = undefined;
    this.#isHeld = false;
    this.#minimumTimeHold = undefined;
    this.#toldOneWay = undefined;
    this.#kept = undefined;
    this.#flagged = [];
    this.#position = undefined;
    this.#hasSchedule = false;
    this.#isAway = false;
    this.#hasEnded = false;
    this.#isEnding = false;
    this.#hasLost = false;
    this.#given = NO_SUPPORTS;
    this.#supports?.close();
    this.#supports = undefined;
    this.#isCommentRefused = false;
    this.#lostAnswers = [];
    this.#lostComments = [];
    this.#delaying.clear();
    this.#delayNoted();
  }

  /**
   * Loads what the candidate makes of the supports of the attempt `snapshot`
   * shows, where it has any that show. Until it loads, the item has those the
   * document turns on.
   */
  async #loadSupports(snapshot: Snapshot): Promise<void> {
    const { supports } = snapshot;
    const kept = this.#kept;
    if (
      this.#supports !== undefined ||
      kept === undefined ||
      [...supports.active, ...supports.offered].every((support) =>
        UNSEEN_SUPPORTS.has(support),
      )
    ) {
      return;
    }
    try {
      const { CandidateSupports } = await import("./supports.js");
      if (this.#kept === kept) {
        this.#supports ??= new CandidateSupports(
          this,
          supports,
          this.#given,
          kept,
        );
        this.requestUpdate();
      }
    } catch {
      // The next snapshot asks for it again.
    }
  }

  /** Shows `snapshot`, and tells the host what changed since the last. */
  #show(snapshot: Snapshot): void {
    const previous = this.#snapshot;
    this.#snapshot = snapshot;
    if (snapshot.item !== undefined) {
      this.#toldOneWay =
        snapshot.item.moves.items.length > 0
          ? undefined
          : (this.#toldOneWay ?? snapshot.item.item);
    }
    this.requestUpdate();
    // The kernel names these only for a delivery with a schedule.
    if (
      (snapshot.status?.awaiting_test_part ??
        snapshot.status?.test_parts_closed_before_start) !== undefined
    ) {
      this.#hasSchedule = true;
      // Until it loads, nothing of the schedule is shown, and the next
      // snapshot asks for it again.
      import("@provatia/player-components/part-schedule").catch(
        () => undefined,
      );
    }
    if (snapshot.breaks !== undefined) {
      // As with the schedule, the next snapshot asks for it again.
      import("@provatia/player-components/breaks").catch(() => undefined);
    }
    // It never rejects.
    void this.#loadSupports(snapshot);
    this.#followBreak(previous, snapshot);
    this.#followStage(snapshot.isAwaitingStage);
    this.#watchLeaving();
    if (previous === undefined) {
      this.#position = snapshot.item?.item;
      return;
    }
    if (snapshot.isConnected && !previous.isConnected) {
      this.#loadAgain();
    }
    const position = snapshot.item?.item;
    const left = previous.item?.item;
    let recorded: Promise<void> | undefined;
    if (position !== left) {
      this.#checkAsked = undefined;
      // The page before the end asks for them again.
      this.#loadLaterParts().catch(() => undefined);
      this.#isCommentRefused = false;
      // One lost as a break began is told once the candidate is back.
      if (position !== undefined && left !== undefined) {
        this.#lostAnswers = [];
        this.#lostComments = [];
      }
      // It delays its response at once, which #tellEnd and #settleDelay below
      // wait for.
      recorded = this.#itemRenderer()?.endRecording();
      this.#takeComment(left);
      this.#checking = undefined;
      this.#isHeld = false;
      this.#minimumTimeHold = undefined;
    }
    if (position !== undefined && position !== this.#position) {
      this.#position = position;
      // Whoever has just asked for it means it with their next press.
      if (
        left !== undefined &&
        (snapshot.positionChange !== "moved" ||
          performance.now() - this.#askedAt > DOUBLE_CLICK_MILLISECONDS)
      ) {
        ignorePresses(this, "item");
        ignorePresses(this, "navigation");
      }
      this.dispatchEvent(new PositionChangedEvent(position));
      if (this.#asked === undefined) {
        // It only moves the focus, and never rejects.
        void this.#focusMoved();
      }
    }
    if (snapshot.state === "completed" && previous.state !== "completed") {
      this.#hasLost ||= this.#itemRenderer()?.hasUnsaved === true;
      this.#hasEnded = true;
      this.#isEnding = true;
      this.#kept?.end();
      void this.updateComplete.then(() => {
        this.renderRoot.querySelector<HTMLElement>(".over h2")?.focus();
      });
    }
    if (position !== left && this.#delaying.size > 0) {
      // It settles once the item has left, and never rejects.
      void this.#settleDelay(left, recorded);
    }
    this.#tellEnd();
    if (
      snapshot.failure !== undefined &&
      snapshot.failure !== previous.failure
    ) {
      this.#fail(snapshot.failure);
    }
    const seconds = Math.ceil(this.#secondsLeft());
    if (
      (seconds <= LAST_SECONDS && seconds !== this.#readAt) ||
      // The kernel takes what was given before a pause for 90 seconds alone.
      (snapshot.state === "suspended" && previous.state !== "suspended")
    ) {
      this.#readAt = seconds;
      // A report reaches the controller by its event, and so does a comment.
      void this.#itemRenderer()?.readResponses();
      this.#commentField()?.save();
    }
  }

  /** Gives the response that `event` reports to the controller. */
  #respond(event: ResponseChangedEvent): void {
    const item = event.item ?? this.#shownItem;
    if (item === undefined) {
      return;
    }
    try {
      this.#controller?.respond(
        item,
        event.identifier,
        event.value,
        event.state,
      );
      this.#isHeld = false;
      this.#forgetCheck();
    } catch (error) {
      this.#fail(error);
    } finally {
      // Once the controller holds the response, so that a page about to
      // be left as it is reported is still left only once confirmed.
      this.#noteReported(event);
    }
  }

  /** Says no more that an answer was checked, as the candidate changes it. */
  #forgetCheck(): void {
    this.#checked = undefined;
    this.#checkedBefore = undefined;
  }

  /** Counts the wait for a stage while one `isAwaited`. */
  #followStage(isAwaited: boolean): void {
    if (!isAwaited) {
      clearTimeout(this.#stageWait);
      this.#stageWait = undefined;
      this.#isStageLate = false;
    } else {
      this.#stageWait ??= setTimeout(() => {
        this.#isStageLate = true;
        this.requestUpdate();
      }, LATE_STAGE_MILLISECONDS);
    }
  }

  /**
   * Hides the question as a break starts, and keeps it hidden after one that
   * ended without the candidate, until they ask for it.
   */
  #followBreak(previous: Snapshot | undefined, snapshot: Snapshot): void {
    const wasShown = this.#isBreakShown(previous);
    this.#isAway =
      snapshot.state !== "completed" &&
      (this.#isAway || snapshot.breaks?.state === "running");
    if (previous !== undefined && !wasShown && this.#isBreakShown(snapshot)) {
      // It only moves the focus, and never rejects.
      void this.#focusBreak();
    }
  }

  /**
   * Whether the screen of a break stands in the place of the question at
   * `snapshot`: not while a client has the attempt suspended, which the notices
   * tell.
   */
  #isBreakShown(snapshot: Snapshot | undefined): boolean {
    return (
      this.#isAway &&
      (snapshot?.state !== "suspended" || snapshot.breaks?.state === "running")
    );
  }

  /** Moves the focus to the heading of the break, once it is shown. */
  async #focusBreak(): Promise<void> {
    await this.updateComplete;
    const screen = this.renderRoot.querySelector("provatia-break");
    await screen?.updateComplete;
    this.#focusOn("item", "provatia-break");
  }

  /**
   * Asks for a break, once the interactions of the item on screen have
   * reported their responses, a recording under way ended.
   */
  async #takeBreak(): Promise<void> {
    const controller = this.#controller;
    const renderer = this.#itemRenderer();
    if (controller === undefined) {
      return;
    }
    try {
      await renderer?.endRecording();
      if (await this.#readAnswers()) {
        await controller.takeBreak();
      }
    } catch (error) {
      // What the kernel refuses a break for, the snapshot tells.
      if (!isRefusal(error) && !(error instanceof ControllerClosedError)) {
        this.#fail(error);
      }
    }
  }

  /**
   * Returns from the break, and shows the question with the focus on it; after
   * a break that has ended, shows it at once.
   */
  async #return(): Promise<void> {
    const controller = this.#controller;
    if (controller === undefined || this.#isReturning) {
      return;
    }
    this.#isReturning = true;
    this.requestUpdate();
    try {
      await controller.returnFromBreak();
      if (controller.snapshot.state === "in_progress") {
        this.#isAway = false;
        await this.#showItem();
      }
    } catch (error) {
      if (!(error instanceof ControllerClosedError)) {
        this.#fail(error);
      }
    } finally {
      this.#isReturning = false;
      this.requestUpdate();
    }
  }

  /**
   * Tells the host that the attempt is completed, once the kernel has answered
   * for the last keys too, those of a comment included, so that the host knows
   * whether it took them.
   */
  #tellEnd(): void {
    const snapshot = this.#snapshot;
    if (
      snapshot !== undefined &&
      this.#isEnding &&
      !snapshot.isHolding &&
      this.#unsavedComments === 0 &&
      this.#delaying.size === 0
    ) {
      this.#isEnding = false;
      this.dispatchEvent(
        new AttemptCompletedEvent(
          snapshot.attempt,
          snapshot.positionChange,
          this.#isAllSaved(snapshot),
        ),
      );
    }
  }

  /** Whether the kernel has all that was given, nothing lost on its way. */
  #isAllSaved(snapshot: Snapshot): boolean {
    return (
      isAllSaved(snapshot) && this.#unsavedComments === 0 && !this.#hasLost
    );
  }

  /**
   * Counts an answer that an interaction has still not reported as its item,
   * `item`, leaves as lost, once `recorded` has settled, the end of a recording
   * under way: what it reports later reaches no one.
   */
  async #settleDelay(
    item: ItemKey | undefined,
    recorded: Promise<void> | undefined,
  ): Promise<void> {
    const left = [...this.#delaying];
    // A recording that cannot be read is not reported, and so lost.
    await recorded?.catch(() => undefined);
    await this.#itemComplete();
    const lost = left.filter((interaction) =>
      this.#delaying.delete(interaction),
    );
    if (lost.length > 0) {
      this.#hasLost = true;
      if (item !== undefined) {
        this.#lostAnswers = [...this.#lostAnswers, item];
      }
      this.#delayNoted();
    }
    // Also where a recording that held nothing was all it waited for.
    this.#tellEnd();
  }

  /**
   * Shows whether an interaction delays the report of a change, or shows an
   * answer that it did not give.
   */
  #delayNoted(): void {
    this.#watchLeaving();
    this.requestUpdate();
  }

  /**
   * Has the browser confirm leaving the page while a response or a comment
   * is not saved, and only then.
   */
  #watchLeaving(): void {
    if (
      this.#delaying.size > 0 ||
      this.#hasUnsaved() ||
      this.#unsavedComments > 0 ||
      this.#snapshot?.isHolding === true
    ) {
      window.addEventListener("beforeunload", this.#confirmLeaving);
    } else {
      window.removeEventListener("beforeunload", this.#confirmLeaving);
    }
  }

  /** Saves what is typed in the comment on `item`, which leaves the screen. */
  #takeComment(item: ItemKey | undefined): void {
    const comment = this.#commentField()?.take();
    if (comment !== undefined) {
      // It handles the save's failures.
      void this.#saveComment(item, comment);
    }
  }

  /**
   * Saves `comment` on `item`, until which the page is left only once
   * confirmed. The comment tells of a refusal while its item is on screen, and
   * a notice does once it has left. `before` is what the kernel may have in its
   * place, which the page knows by itself of an item that it has shown.
   */
  async #saveComment(
    item: ItemKey | undefined,
    comment: string,
    before?: readonly string[],
  ): Promise<void> {
    const controller = this.#controller;
    if (item === undefined || controller === undefined) {
      return;
    }
    const last = this.#comments.get(item);
    const unsaved = {
      comment,
      before: before ?? [
        ...(last?.before ?? [this.#commentField()?.comment ?? ""]),
        ...(last === undefined ? [] : [last.comment]),
      ],
    };
    const settle = () => {
      if (this.#comments.get(item) === unsaved) {
        this.#comments.delete(item);
      }
    };
    this.#comments.set(item, unsaved);
    this.#unsavedComments += 1;
    this.#watchLeaving();
    try {
      await controller.comment(item, comment);
      settle();
      this.#lostComments = this.#lostComments.filter(
        (lost) => lost.item !== item,
      );
    } catch (error) {
      // One of the attempt opened before may be on an item not shown since.
      if (isRefusal(error) || error instanceof ItemNotOnScreenError) {
        settle();
        if (item === this.#shownItem) {
          this.#isCommentRefused = true;
        } else {
          this.#hasLost = true;
          this.#lostComments = [
            ...this.#lostComments,
            { item, isElsewhere: false },
          ];
        }
      } else if (!isLateInput(error)) {
        this.#fail(error);
      }
    } finally {
      this.#unsavedComments -= 1;
      this.#watchLeaving();
      this.#tellEnd();
      this.requestUpdate();
    }
  }

  /** Tells the host of `error` with a `PlayerFailedEvent`. */
  #fail(error: unknown, isOpening = false): void {
    this.dispatchEvent(new PlayerFailedEvent(asError(error), isOpening));
  }

  /**
   * Loads what no question needs to be shown: the components of other pages,
   * with their words in the locale shown, and what keeps the bars from hiding
   * the question, which no page waits for. Where a part does not load, as
   * without a connection, the next question, the end, and the page that needs
   * the components ask for both again.
   */
  async #loadLaterParts(): Promise<void> {
    this.#loadBars().catch(() => undefined);
    if (this.#shown !== undefined) {
      await loadLaterComponents(this.#shown);
    }
  }

  async #loadBars(): Promise<void> {
    const { Bars } = await import("./bars.js");
    if (!this.#hasBars) {
      this.#hasBars = true;
      new Bars(this, (bar) => {
        if (this.#checking !== undefined && this.#asked !== undefined) {
          // Why the end that was asked for waits stands below the control.
          bar.scrollIntoView({ block: "nearest" });
        }
      });
    }
  }

  /**
   * What `load` loads, which is asked for again until it has loaded, while
   * `isAwaited`. The host is told of the first failure.
   */
  async #loadWhile<Part>(
    isAwaited: () => boolean,
    load: () => Promise<Part>,
  ): Promise<Part | undefined> {
    let isTold = false;
    while (isAwaited()) {
      try {
        return await load();
      } catch (error) {
        if (!isTold) {
          isTold = true;
          this.#fail(error);
        }
        await new Promise((resolve) => {
          setTimeout(resolve, AGAIN_MILLISECONDS);
        });
      }
    }
    return undefined;
  }

  /** Notes whether the host has assigned elements to the slot `slot`. */
  #noteSlot(slot: HTMLSlotElement): void {
    const filled = new Set(this.#filled);
    if (slot.assignedElements().length > 0) {
      filled.add(slot.name);
    } else {
      filled.delete(slot.name);
    }
    this.#filled = filled;
    this.requestUpdate();
  }

  /** Has the item, the feedback, and the review ask again for what failed. */
  #loadAgain(): void {
    for (const shown of this.renderRoot.querySelectorAll<
      HTMLElement & Partial<Pick<ProvatiaItem, "loadAgain">>
    >(
      "provatia-item, provatia-test-feedback, provatia-modal-feedback, provatia-review",
    )) {
      // All but the item are plain elements until their code has loaded.
      shown.loadAgain?.();
    }
  }

  /** The built-in item renderer, which the `item` region holds. */
  #itemRenderer(): ProvatiaItem | null {
    return this.renderRoot.querySelector("provatia-item");
  }

  /**
   * The candidate's comment on the item on screen, where it takes one and its
   * code has loaded: until then it holds nothing.
   */
  #commentField(): ProvatiaComment | null {
    return this.renderRoot.querySelector<ProvatiaComment>(
      "provatia-comment:defined",
    );
  }

  /**
   * Shows the page that comes before the end, or before the next question where
   * the one on screen is not answered, once the interactions of the item on
   * screen have reported their responses, and moves the focus to it.
   */
  async #check(asked: "move" | "end"): Promise<void> {
    if (this.#snapshot?.item === undefined) {
      return;
    }
    const asking = Symbol("asking");
    const isAsked = () => this.#checkAsked === asking;
    this.#checkAsked = asking;
    this.requestUpdate();
    let isRead = true;
    try {
      await Promise.all([
        this.#itemRenderer()?.readResponses(),
        this.#loadWhile(isAsked, () => this.#loadLaterParts()),
      ]);
    } catch (error) {
      this.#fail(error);
      isRead = false;
    }
    if (!isAsked()) {
      return;
    }
    this.#checkAsked = undefined;
    this.requestUpdate();
    if (!isRead) {
      return;
    }
    this.#checking = asked;
    this.requestUpdate();
    await this.updateComplete;
    await this.renderRoot.querySelector("provatia-answer-check")
      ?.updateComplete;
    this.#focusOn("check", "provatia-answer-check");
  }

  /**
   * Shows the item on screen, which takes the focus. `hold` is the minimum
   * time that keeps the candidate there, if one does.
   */
  async #showItem(hold?: MinimumTimeHold): Promise<void> {
    this.#checking = undefined;
    this.#minimumTimeHold = hold;
    this.requestUpdate();
    await this.focusQuestion();
  }

  /**
   * Moves the focus to the item on screen once it shows all of its content,
   * since a screen reader says what is there as the focus comes, unless the
   * candidate has gone on or somewhere else meanwhile.
   */
  async #arrive(): Promise<void> {
    const root = this.renderRoot as ShadowRoot;
    const from = root.activeElement;
    const item = this.#shownItem;
    await this.#itemComplete();
    const { activeElement } = root;
    if (
      item === this.#shownItem &&
      (activeElement === null || activeElement === from)
    ) {
      this.#focusOn("item");
    }
  }

  /** Resolves once the item on screen, if one is, shows all of its content. */
  async #itemComplete(): Promise<void> {
    await this.updateComplete;
    // Content that cannot be shown is told of by its event.
    await this.#itemRenderer()?.updateComplete.catch(() => undefined);
  }

  /**
   * Gives the focus, where it went with the question as it was submitted, to
   * the interaction it was submitted through, or else to the question.
   */
  async #focusSubmitted(): Promise<void> {
    await this.#itemComplete();
    const through = this.#submittedThrough;
    if (
      document.activeElement === document.body &&
      (through === undefined ||
        this.#itemRenderer()?.focusInteraction(through) !== true)
    ) {
      this.#focusOn("item");
    }
  }

  /**
   * Moves the focus to the item that the kernel moved the candidate to, as at
   * the end of a section's time, where it was on what that took away, or on
   * the region of the item, which stays.
   */
  async #focusMoved(): Promise<void> {
    await this.#itemComplete();
    if (
      document.activeElement === document.body ||
      this.renderRoot.querySelector('[part="item"]:focus')
    ) {
      this.#focusOn("item");
    }
  }

  /**
   * Moves the focus to the region `part`, or to the element `within` it, and
   * its start into sight where it lies above the screen. One that has the focus
   * already loses it for a frame: a screen reader says what is there as the
   * focus comes, and is told of none that stays.
   */
  #focusOn(part: string, within = ""): void {
    const region = this.renderRoot.querySelector(`[part="${part}"]`);
    const target = this.renderRoot.querySelector<HTMLElement>(
      `[part="${part}"] ${within}`,
    );
    if (target?.matches(":focus") === true) {
      target.blur();
      requestAnimationFrame(() => {
        if (document.activeElement === document.body) {
          target.focus({ preventScroll: true });
        }
      });
    } else {
      target?.focus({ preventScroll: true });
    }
    if (region !== null && region.getBoundingClientRect().top < 0) {
      region.scrollIntoView();
    }
  }

  /**
   * Has the interactions of the item on screen report their responses: text
   * the candidate has just typed, or a response or state that a portable
   * custom interaction changed without telling. A comment goes before the move
   * too, since a press need not take the focus out of its field, and the item
   * may take none once it has been left. Resolves to whether the candidate may
   * leave the item: one that shows an answer that is not saved keeps them the
   * first time they ask, since their very press may have brought the words that
   * say so.
   */
  async #readAnswers(): Promise<boolean> {
    this.#commentField()?.save();
    await this.#itemRenderer()?.readResponses();
    if (!this.#hasUnsaved() || this.#keptAt === this.#shownItem) {
      return true;
    }
    this.#keptAt = this.#shownItem;
    await this.#showItem();
    return false;
  }

  /**
   * Carries out a navigation operation on the open attempt, unless one is in
   * progress, which the navigation shows meanwhile, once the item renderer has
   * had the interactions of the item on screen report their responses; it is
   * let go where the kernel moves the candidate on meanwhile, as at the end of
   * the item's time, since it would leave an item they have not seen. It lasts
   * as long as the kernel does not answer, of which the notices tell the
   * candidate. Its failure is reported with a `PlayerFailedEvent`, unless the
   * player tells the candidate why it waits, the player closed the attempt, or
   * the attempt ended meanwhile.
   */
  async #navigate(
    asked: "move" | "end" | "submission",
    operation: (controller: AttemptController) => Promise<void>,
  ): Promise<void> {
    const controller = this.#controller;
    if (controller === undefined || this.#asked !== undefined) {
      return;
    }
    const from = controller.snapshot.item?.item;
    this.#asked = asked;
    this.#askedAt = performance.now();
    this.#isHeld = false;
    this.#minimumTimeHold = undefined;
    this.requestUpdate();
    try {
      if (!(await this.#readAnswers())) {
        return;
      }
      if (controller.snapshot.item?.item === from) {
        await operation(controller);
      } else {
        await this.#focusMoved();
      }
    } catch (error) {
      const wait = secondsUntilAllowed(error);
      if (error instanceof UnsentResponseError || isBrokenConstraint(error)) {
        // The notices and the item tell what to change.
        await this.#showItem();
      } else if (wait !== undefined && this.#checking === "end") {
        // The candidate stays on the page, and is told when to ask again.
        this.#minimumTimeHold = {
          holds: asked === "end" ? "test_end" : "test_part_end",
          seconds: wait,
        };
      } else if (wait !== undefined) {
        await this.#showItem({ holds: "move", seconds: wait });
      } else if (isHeldBack(error)) {
        this.#isHeld = true;
        await this.#showItem();
      } else if (
        !(error instanceof ControllerClosedError) &&
        controller.snapshot.state !== "completed"
      ) {
        this.#fail(error);
      }
    } finally {
      this.#asked = undefined;
      this.requestUpdate();
    }
  }

  /**
   * Submits the item on screen, which the item renderer `renderer` shows,
   * through `submission`, an operation of `controller` that submits it,
   * unless its session control has its responses validated and a portable
   * custom interaction it shows reports its response invalid.
   */
  async #submit(
    controller: AttemptController,
    renderer: ProvatiaItem | undefined,
    submission: () => Promise<void>,
  ): Promise<void> {
    const { item } = controller.snapshot;
    const isValid =
      item?.validate_responses !== true ||
      renderer === undefined ||
      (await renderer.reportValidity());
    if (controller.snapshot.item?.item !== item?.item) {
      await this.#focusMoved();
    } else if (isValid) {
      await submission();
    } else {
      await this.#showItem();
    }
  }

  /**
   * Makes `move`, and moves the focus to the item moved to. A move that
   * submits the item on screen, which the item renderer `renderer` shows,
   * as the kernel reports a move to the next item does in a test part
   * navigated in linear mode with individual submission, is a submission.
   */
  async #move(
    controller: AttemptController,
    renderer: ProvatiaItem | undefined,
    move: Move,
  ): Promise<void> {
    const from = controller.snapshot.item;
    const moving = () =>
      this.#leave(controller, () => controller.navigate(move));
    await (move.move === "next" && from?.moves.next_submits === true
      ? this.#submit(controller, renderer, moving)
      : moving());
    const to = controller.snapshot.item?.item;
    if (to !== undefined && to !== from?.item) {
      await this.#showItem();
    }
  }

  /**
   * Carries out `operation`, which leaves the item on screen, once a recording
   * under way in it is ended and reported: the kernel takes none for an item
   * that the operation closes. It is let go where the kernel moves the
   * candidate on.
   */
  async #leave(
    controller: AttemptController,
    operation: () => Promise<void>,
  ): Promise<void> {
    const from = controller.snapshot.item?.item;
    await this.#itemRenderer()?.endRecording();
    if (controller.snapshot.item?.item === from) {
      await operation();
    }
  }

  /**
   * What stands in the place of the item while one is still to come, and of
   * one that may not be reviewed.
   */
  #state(snapshot: Snapshot | undefined, locale: Locale) {
    const { player } = locale.strings;
    if (!this.baseUrl || !this.token) {
      return player.noAttempt;
    }
    if (this.#opening === "slow") {
      return player.opening;
    }
    if (snapshot?.isAwaitingStage === true) {
      const { timers } = snapshot;
      const rests =
        timers.length > 0 && timers.every(({ running }) => !running);
      return [
        player.awaitingStage,
        ...(rests ? [player.timeRests] : []),
        ...(this.#isStageLate ? [player.lateStage] : []),
      ].join(" ");
    }
    return isHandedIn(snapshot) && !this.#isAway ? player.handedIn : nothing;
  }

  /**
   * How the completed attempt of `snapshot` ended, unless the candidate came
   * back to review it.
   */
  #over(snapshot: Snapshot | undefined, locale: Locale) {
    if (
      snapshot?.state !== "completed" ||
      (!this.#hasEnded && snapshot.review?.items.length !== 0)
    ) {
      return nothing;
    }
    const { player } = locale.strings;
    const over: Partial<Record<Snapshot["positionChange"], string>> =
      player.over;
    const said =
      this.#hasEnded && this.#isAllSaved(snapshot)
        ? player.allSaved
        : snapshot.isHolding || this.#unsavedComments > 0
          ? player.sending
          : undefined;
    // The heading takes the focus as the attempt ends; what is sent after
    // that is said in the status region, written without white space so
    // that it is empty, and takes no place, until it says something.
    return html`<div class="over" lang=${locale.language}>
      <h2 tabindex="-1">
        <bdi>${over[snapshot.positionChange] ?? over.ended}</bdi>
      </h2>
      <p role="status">${said && html`<bdi>${said}</bdi>`}</p>
    </div>`;
  }

  /** The control by which the candidate has the answer to `item` checked. */
  #submission(item: Snapshot["item"], isBusy: boolean, locale: Locale) {
    if (item?.markup === undefined || item.submission_mode !== "individual") {
      return nothing;
    }
    return keyed(
      item.item,
      html`<provatia-submission
        .markup=${item.markup}
        .submissions=${this.#submissions}
        .asks=${asksForAnswer(item.markup)}
        .shows=${item.submission_shows}
        .left=${item.submissions_left}
        .isClosed=${item.item_state === "closed"}
        .isChecked=${item.item === this.#checked}
        .isCheckedBefore=${item.item === this.#checkedBefore}
        .busy=${isBusy}
        .locale=${locale}
      ></provatia-submission>`,
    );
  }

  protected override render() {
    const snapshot = this.#snapshot;
    // Nothing of the question is in the page on a break.
    const isAway = this.#isAway;
    const item = isAway ? undefined : snapshot?.item;
    const locale = this.#shown;
    if (locale === undefined) {
      return nothing;
    }
    const isSuspended = snapshot?.state === "suspended";
    const isBusy = this.#asked !== undefined || isSuspended;
    const {
      items = [],
      first_number: first = 1,
      without_interaction: withoutInteraction = [],
      titles,
    } = item?.moves ?? {};
    const lastNumber = item?.test_part_last_number;
    const answered = snapshot === undefined ? [] : answeredItems(snapshot);
    const questions =
      snapshot === undefined ? undefined : questionsAnswered(snapshot);
    const answerCheck = (asked: "move" | "end") =>
      html`<provatia-answer-check
        .asked=${asked}
        .moves=${item?.moves}
        .answered=${answered}
        .questions=${questions}
        .endWaits=${item?.end_waits_for_answers ?? false}
        .endsWithTime=${
          snapshot?.untilDeliveryEnd !== undefined ||
          snapshot?.timers.some(({ unit }) => unit === "test") === true
        }
        .questionsFollow=${item !== undefined && lastNumber === undefined}
        .unanswered=${snapshot !== undefined && isUnanswered(snapshot)}
        .flagged=${this.#flagged}
        .position=${item?.item}
        .busy=${isBusy}
        .locale=${locale}
      ></provatia-answer-check>`;
    const numbers = item === undefined ? undefined : numbersOf(item);
    const title = item === undefined ? undefined : titles?.[item.item];
    const noteSlot = (event: Event) => {
      this.#noteSlot(event.target as HTMLSlotElement);
    };
    // The page before the end has nothing to highlight, nor most supports
    // anything to change there, as where no question is shown.
    const isQuestionShown =
      item?.markup !== undefined && this.#checking === undefined;
    const breaks = item === undefined ? undefined : snapshot?.breaks;
    const supports = this.#supports?.active ?? this.#given;
    // None on a break: "Display", left open in what is hidden, would keep
    // the candidate from everything else.
    const supportControls = isAway
      ? []
      : (this.#supports?.controls(
          locale,
          isQuestionShown || snapshot?.state === "completed",
        ) ?? []);
    const tools = [
      "tools",
      html`<div
        part="toolbar"
        ?hidden=${
          isAway ||
          (!isQuestionShown &&
            !this.#filled.has("toolbar") &&
            !this.#filled.has("tools") &&
            supportControls.length === 0 &&
            breaks === undefined)
        }
      >
        <slot name="toolbar" @slotchange=${noteSlot}>
          <provatia-toolbar .locale=${locale}>
            ${
              isQuestionShown
                ? html`<button
                    class="provatia-button"
                    lang=${locale.language}
                    @mousedown=${(event: MouseEvent) => {
                      // Pressing it would clear the text the candidate
                      // selected to highlight.
                      event.preventDefault();
                    }}
                    @click=${() => {
                      void this.#itemRenderer()?.highlight();
                    }}
                  >
                    ${locale.strings.toolbar.highlight}
                  </button>`
                : nothing
            }
            ${supportControls}
            ${
              breaks !== undefined
                ? html`<provatia-break-control
                    .breaks=${breaks}
                    .isRecording=${this.#isRecording}
                    .isPaused=${isSuspended}
                    .position=${item?.item}
                    .locale=${locale}
                  ></provatia-break-control>`
                : nothing
            }
            <slot name="tools" @slotchange=${noteSlot}></slot>
          </provatia-toolbar>
        </slot>
      </div>`,
    ] as const;
    const isNarrow = this.#narrow.matches;
    const states = [
      "states",
      html`<div
        class="states ${isNarrow ? "top" : ""}"
        ?hidden=${
          snapshot?.state === "completed" ||
          snapshot?.breaks?.state === "running"
        }
      >
        <div part="saves">
          <slot name="saves">
            <provatia-save-indicator
              .state=${
                snapshot === undefined
                  ? undefined
                  : saveState(snapshot, {
                      isDelayed: this.#delaying.size > 0,
                      hasUnsaved: this.#hasUnsaved(),
                    })
              }
              .locale=${locale}
            ></provatia-save-indicator>
          </slot>
        </div>
        <div part="timers">
          <slot name="timers">
            <provatia-timers
              .timers=${snapshot?.timers ?? []}
              .deliveryEnd=${snapshot && deliveryEndAhead(snapshot)}
              .place=${title ?? numbers}
              .warningMinutes=${snapshot?.timeWarningMinutes}
              .locale=${locale}
            ></provatia-timers>
          </slot>
        </div>
      </div>`,
    ] as const;
    return html`
      <div part="header" ?hidden=${!this.#filled.has("header")}>
        <slot name="header" @slotchange=${noteSlot}></slot>
      </div>
      <div class="bar ${isNarrow ? "" : "top"}">
        ${repeat(
          isNarrow ? [states, tools] : [tools, states],
          ([name]) => name,
          ([, shown]) => shown,
        )}
      </div>
      <section
        part="item"
        ?hidden=${this.#checking !== undefined}
        ?data-wide=${(item?.stimuli.length ?? 0) > 0}
        aria-label=${item === undefined ? nothing : locale.strings.item.region}
        tabindex="-1"
      >
        <span id="item-label" lang=${locale.language}>
          ${
            title ??
            (numbers === undefined
              ? nothing
              : lastNumber === undefined
                ? locale.strings.progress.question(numbers)
                : locale.strings.progress.place(numbers, lastNumber))
          }
        </span>
        <p class="state" role="status" lang=${locale.language}>
          <bdi>${this.#state(snapshot, locale)}</bdi>
        </p>
        ${
          this.#hasSchedule
            ? html`<provatia-part-schedule
                .snapshot=${snapshot}
                .locale=${locale}
              ></provatia-part-schedule>`
            : nothing
        }
        ${
          this.#isBreakShown(snapshot)
            ? html`<provatia-break
                .snapshot=${snapshot}
                .busy=${this.#isReturning}
                .locale=${locale}
              ></provatia-break>`
            : nothing
        }
        ${this.#over(snapshot, locale)}
        ${cache(
          isAway
            ? nothing
            : html`<slot name="item">
                <provatia-item
                  .base=${this.baseUrl}
                  .markup=${item?.markup}
                  .itemKey=${item?.item}
                  .stimuli=${item?.stimuli ?? []}
                  .rubricBlocks=${item?.rubric_blocks ?? []}
                  .catalogCards=${item?.catalog_cards ?? []}
                  .portableCustomInteractions=${item?.portable_custom_interactions ?? []}
                  .status=${item?.item_state ?? "interacting"}
                  .secondsLeft=${this.#secondsLeft}
                  .registry=${this.registry}
                  .locale=${locale}
                  .responses=${snapshot?.responses ?? {}}
                  .states=${snapshot?.states ?? {}}
                  .brokenConstraints=${snapshot?.brokenConstraints ?? {}}
                  .readOnly=${isSuspended}
                  .highlights=${snapshot?.highlights ?? []}
                  .supports=${supports}
                  .showsModalFeedback=${false}
                  @provatia-response-kept=${this.#noteReported}
                  @provatia-response-changed=${(
                    event: ResponseChangedEvent,
                  ) => {
                    if (!(event.currentTarget as ProvatiaItem).isConnected) {
                      // A recording that a break of another page ended is
                      // whole only once the item has left the page.
                      this.#respond(event);
                    }
                  }}
                >
                  ${this.#submission(item, isBusy, locale)}
                </provatia-item>
                ${
                  item === undefined
                    ? nothing
                    : html`<provatia-test-feedback
                          .base=${this.baseUrl}
                          .feedback=${item.test_feedback}
                          .catalogCards=${item.catalog_cards ?? []}
                          .supports=${supports}
                          .registry=${this.registry}
                          .locale=${locale}
                        ></provatia-test-feedback>
                        ${
                          item.comments_allowed
                            ? // One of each item's own, so that the text typed on one
                              // item does not stay in the field of the next.
                              keyed(
                                item.item,
                                html`<provatia-comment
                                  .comment=${snapshot?.comment}
                                  .refused=${this.#isCommentRefused}
                                  .readOnly=${isSuspended}
                                  .locale=${locale}
                                ></provatia-comment>`,
                              )
                            : nothing
                        }`
                }
                ${
                  snapshot?.state === "completed"
                    ? html`<provatia-review
                        .base=${this.baseUrl}
                        .review=${snapshot.review}
                        .supports=${supports}
                        .registry=${this.registry}
                        .locale=${locale}
                      ></provatia-review>`
                    : nothing
                }
              </slot>`,
        )}
      </section>
      <section part="check" ?hidden=${this.#checking === undefined}>
        ${
          this.#checking === "move"
            ? answerCheck("move")
            : html`<slot name="check"
                >${this.#checking === "end" ? answerCheck("end") : nothing}</slot
              >`
        }
      </section>
      <div class="bottom">
        <div part="notices">
          <slot name="notices">
            <provatia-notices
              .snapshot=${snapshot}
              .isAway=${isAway}
              .asked=${this.#asked ?? (this.#checkAsked && "check")}
              .held=${this.#isHeld}
              .minimumTimeHold=${this.#minimumTimeHold}
              .oneWay=${
                this.#checking === undefined &&
                item !== undefined &&
                item.item === this.#toldOneWay &&
                !item.moves.next_ends_test
              }
              .lostAnswers=${this.#lostAnswers}
              .lostComments=${this.#lostComments}
              .comments=${
                this.#unsavedComments > 0 ||
                // A pause ends the recording, and takes what was typed.
                (isSuspended && this.#delaying.size > 0)
                  ? "saving"
                  : this.#hasLost || this.#isCommentRefused
                    ? "unsaved"
                    : undefined
              }
              .locale=${locale}
            ></provatia-notices>
          </slot>
        </div>
        <div
          part="navigation"
          ?hidden=${this.#checking !== undefined || item === undefined}
        >
          <slot name="navigation">
            <provatia-navigation
              .moves=${item?.moves}
              .busy=${isBusy}
              .locale=${locale}
            >
              ${
                item === undefined
                  ? nothing
                  : html`<provatia-progress
                      .numbers=${numbers}
                      .lastNumber=${lastNumber}
                      .items=${items}
                      .firstNumber=${first}
                      .answered=${answered}
                      .questions=${questions}
                      .titles=${titles}
                      .chosenLabels=${snapshot === undefined ? {} : chosenLabels(snapshot)}
                      .withoutInteraction=${withoutInteraction}
                      .flagged=${this.#flagged}
                      .position=${item.item}
                      .busy=${isBusy}
                      .hasUnstored=${snapshot?.hasUnstored === true}
                      .locale=${locale}
                    ></provatia-progress>`
              }
            </provatia-navigation>
          </slot>
        </div>
      </div>
      <div part="footer" ?hidden=${!this.#filled.has("footer")}>
        <slot name="footer" @slotchange=${noteSlot}></slot>
      </div>
      <div part="dialogs">
        <slot name="dialogs">
          <provatia-modal-feedback
            .base=${this.baseUrl}
            .submissions=${this.#submissions}
            .markup=${item?.markup}
            .catalogCards=${item?.catalog_cards ?? []}
            .supports=${supports}
            .registry=${this.registry}
            .locale=${locale}
            @close=${() => {
              // It never rejects.
              void this.#focusSubmitted();
            }}
          ></provatia-modal-feedback>
        </slot>
      </div>
    `;
  }
}

customElements.define("provatia-player", ProvatiaPlayer);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-player": ProvatiaPlayer;
  }
}
