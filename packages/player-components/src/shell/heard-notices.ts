import { css } from "lit";

import { adoptable } from "../content/content-styles.js";
import { ProvatiaNotices, type ToldLimit } from "./notices.js";
import { isSounding } from "./sounding.js";
import { deliveryEndAhead, limitsShown } from "./time-left.js";

/**
 * How long after a key or a press a pause is said again. Chosen: a screen
 * reader falls silent at each key, and speaks whole to whoever has stopped.
 */
const QUIET_MILLISECONDS = 1_000;

/**
 * The least time between two times a pause is said again. Chosen: longer than
 * saying it takes.
 */
const AGAIN_MILLISECONDS = 8_000;

/**
 * How long a status is in the page before its words are: a screen reader says
 * what changes in one that it follows, and not what it holds as it comes.
 */
const FOLLOWED_MILLISECONDS = 100;

/**
 * How often what waits for a recording looks whether it is over, and how long
 * it is over before anything is said. Chosen: longer than the gap between two
 * plays, or between what is heard and the recording of the answer.
 */
const STILL_MILLISECONDS = 500;

/** The controls that take nothing now, as while the attempt is suspended. */
const CLOSED = '[aria-disabled="true"], [readonly]';

/** The keys, besides those of characters, that write or press. */
const WRITING = ["Enter", "Backspace", "Delete"];

/** What takes no room beside what is shown, and is not seen. */
const UNSEEN = adoptable(css`
  :host {
    position: absolute;
    width: var(--provatia-semantic-size-border-default);
    height: var(--provatia-semantic-size-border-default);
    overflow: hidden;
    clip-path: inset(50%);
  }
`);

/** The status in each place that words are said from. */
const statuses = new WeakMap<ParentNode, HTMLElement>();

/** Says `words`, in `language`, from within `place`, where nobody sees them. */
function say(
  place: HTMLElement | ShadowRoot,
  words: readonly string[],
  language: string,
): void {
  let status = statuses.get(place);
  if (status === undefined) {
    status = document.createElement("div");
    status.role = "status";
    status.ariaAtomic = "false";
    statuses.set(place, status);
    const host = document.createElement("div");
    const root = host.attachShadow({ mode: "open" });
    root.adoptedStyleSheets = [UNSEEN];
    root.append(status);
    place.append(host);
  }
  status.lang = language;
  for (const text of words) {
    const said = document.createElement("p");
    said.textContent = text;
    setTimeout(() => status.append(said), FOLLOWED_MILLISECONDS);
    // Whoever reads through the page meets the notice alone.
    setTimeout(() => said.remove(), AGAIN_MILLISECONDS - QUIET_MILLISECONDS);
  }
}

/** The dialog that is open beneath `root`, in the components there too. */
function openDialog(root: ParentNode): HTMLDialogElement | undefined {
  for (const element of root.querySelectorAll("*")) {
    const dialog =
      element instanceof HTMLDialogElement && element.open
        ? element
        : element.shadowRoot && openDialog(element.shadowRoot);
    if (dialog) {
      return dialog;
    }
  }
  return undefined;
}

/**
 * Has the notices heard where the status that shows them does not reach: from
 * within an open dialog, since that takes the rest of the page from assistive
 * technology, and again to whoever writes on, or presses a control, that the
 * pause has closed, since a screen reader falls silent at the next key
 * (`specs/player/shell` "Notices beneath a dialog" and "Pause said again"). And
 * has those that come over a recording heard once it is over ("Nothing said
 * over a recording").
 */
class HeardNotices {
  readonly #notices: ProvatiaNotices;
  #shown: readonly string[] = [];
  /** What the notices began to say, and the times they told, not heard yet. */
  #awaited: readonly string[] = [];
  #awaitedTimes: readonly ToldLimit[] = [];
  #timesShown: readonly ToldLimit[] = [];
  /** Waits for a recording to be over. */
  #still: ReturnType<typeof setTimeout> | undefined;
  #quiet: ReturnType<typeof setTimeout> | undefined;
  #saidAt = -Infinity;

  constructor(notices: ProvatiaNotices) {
    this.#notices = notices;
    const page = notices.getRootNode();
    page.addEventListener("click", (event) => this.#noteTry(event), true);
    page.addEventListener(
      "keydown",
      (event) => {
        const { key, ctrlKey, metaKey } = event as KeyboardEvent;
        if (
          (key.length === 1 || WRITING.includes(key)) &&
          !ctrlKey &&
          !metaKey
        ) {
          this.#noteTry(event);
        }
      },
      true,
    );
  }

  /**
   * Has what the notices show since the last time heard: where they stand, from
   * an open dialog, or once a recording that plays or is made is over.
   */
  follow(): void {
    const shown = this.#textsOf("[data-notice] bdi");
    const { timesLeft } = this.#notices;
    this.#awaited = [
      ...this.#awaited,
      ...shown.filter((text) => !this.#shown.includes(text)),
    ];
    this.#awaitedTimes = [
      ...this.#awaitedTimes,
      ...timesLeft.filter((told) => !this.#timesShown.includes(told)),
    ];
    this.#shown = shown;
    this.#timesShown = timesLeft;
    if (this.#still === undefined && this.#awaited.length > 0) {
      this.#sayAwaited(false);
    }
    // Words that the status holds as it is followed again could be said again.
    if (this.#still === undefined && shown.length === 0) {
      this.#status.ariaLive = null;
    }
  }

  /**
   * Says what was not heard yet, or, over a recording, waits until that is
   * over; `hasWaited` where it was not when last looked.
   */
  #sayAwaited(hasWaited: boolean): void {
    const page = this.#notices.getRootNode() as ParentNode & Node;
    const sounds = isSounding(page);
    if (sounds || hasWaited) {
      // A screen reader reads this after the page has changed.
      this.#status.ariaLive = "off";
      this.#still = setTimeout(
        () => this.#sayAwaited(sounds),
        STILL_MILLISECONDS,
      );
      return;
    }
    this.#still = undefined;
    const words = [
      ...this.#awaited.filter((text) => this.#shown.includes(text)),
      ...this.#timesPassed(),
    ];
    this.#awaited = [];
    this.#awaitedTimes = [];
    const place =
      openDialog(page) ??
      (this.#status.ariaLive === "off"
        ? (this.#notices.renderRoot as ShadowRoot)
        : undefined);
    if (place !== undefined) {
      say(place, words, this.#notices.locale.language);
    }
  }

  /** What is left now of each time whose notice went before it was heard. */
  #timesPassed(): readonly string[] {
    const { snapshot } = this.#notices;
    const limits =
      snapshot === undefined
        ? []
        : limitsShown(snapshot.timers, deliveryEndAhead(snapshot));
    return [
      ...new Map(
        this.#awaitedTimes.map((told) => [told.identifier, told]),
      ).values(),
    ]
      .filter((told) => !this.#timesShown.includes(told))
      .flatMap((told) => {
        const now = limits.find(
          ({ identifier }) => identifier === told.identifier,
        );
        return now === undefined
          ? []
          : [this.#notices.textOf({ ...told, seconds: now.seconds })];
      });
  }

  /** The status that shows the notices. */
  get #status(): Element {
    const shown = this.#notices.renderRoot.querySelector('[part="notices"]');
    return shown ?? this.#notices;
  }

  #textsOf(selectors: string): readonly string[] {
    return Array.from(
      this.#notices.renderRoot.querySelectorAll(selectors),
      ({ textContent }) => textContent.trim(),
    );
  }

  /** Says the pause again once `event` was the last to reach what it closed. */
  #noteTry(event: Event): void {
    const isClosed = event
      .composedPath()
      .some((target) => target instanceof Element && target.matches(CLOSED));
    if (!isClosed || this.#textsOf('[data-notice="suspended"]').length === 0) {
      return;
    }
    clearTimeout(this.#quiet);
    this.#quiet = setTimeout(
      () => {
        this.#saidAt = performance.now();
        say(
          this.#notices.renderRoot as ShadowRoot,
          this.#textsOf('[data-notice="suspended"] bdi'),
          this.#notices.locale.language,
        );
      },
      Math.max(
        QUIET_MILLISECONDS,
        this.#saidAt + AGAIN_MILLISECONDS - performance.now(),
      ),
    );
  }
}

const heard = new WeakMap<ProvatiaNotices, HeardNotices>();

ProvatiaNotices.prototype.makeHeard = function () {
  let following = heard.get(this);
  if (following === undefined) {
    following = new HeardNotices(this);
    heard.set(this, following);
  }
  following.follow();
};
