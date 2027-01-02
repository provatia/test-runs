import { css } from "lit";

import { adoptable } from "../content/content-styles.js";
import { ProvatiaNotices } from "./notices.js";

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
 * (`specs/player/shell` "Notices beneath a dialog" and "Pause said again").
 */
class HeardNotices {
  readonly #notices: ProvatiaNotices;
  #shown: readonly string[] = [];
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

  /** Says what the notices show since the last time from an open dialog. */
  follow(): void {
    const shown = this.#textsOf("[data-notice] bdi");
    const fresh = shown.filter((text) => !this.#shown.includes(text));
    this.#shown = shown;
    const dialog =
      fresh.length === 0
        ? undefined
        : openDialog(this.#notices.getRootNode() as ParentNode & Node);
    if (dialog !== undefined) {
      say(dialog, fresh, this.#notices.locale.language);
    }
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
