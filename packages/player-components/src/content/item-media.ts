import type { ReactiveController, ReactiveControllerHost } from "lit";

import {
  type ActiveSupports,
  holdsRecordings,
} from "../accessibility/active-supports.js";
import type { InteractionComponent } from "../interactions/renderer.js";
import {
  isContentChanged,
  renewAssets,
  withoutGrants,
} from "./content-changes.js";
import { followCover, isCovered } from "./covered-page.js";
import { hasFailed, microphoneAnswered } from "./play-media.js";

/** A component that shows content: the item renderer, or one of feedback. */
interface ContentHost extends ReactiveControllerHost, HTMLElement {
  readonly renderRoot: ParentNode;
  readonly isUpdatePending: boolean;
  readonly supports: ActiveSupports;
  /** Whether a client has the attempt suspended. */
  readonly suspended: boolean;
  readonly locale: unknown;
  /** The key of the question, where it shows one, and what that holds. */
  readonly itemKey?: unknown;
  readonly markup?: unknown;
  readonly stimuli?: unknown;
  readonly rubricBlocks?: unknown;
  readonly catalogCards?: unknown;
  /** Called with the body of the question, drawn anew, before it is shown. */
  keepMedia?: ((drawn: ShadowRoot | undefined) => void) | undefined;
}

/** How the component that plays an audio or a video has it play. */
export interface Playing {
  /**
   * Plays media that starts by itself, as it is first shown, or that goes on by
   * itself after it stood still; none where the candidate alone plays it.
   */
  readonly goOn?: () => void;
  /**
   * Where the media stands, in seconds, until the plays have ended that it
   * makes by itself, then `undefined`: until its first end, unless given.
   */
  readonly awaitedAt?: () => number | undefined;
  /**
   * Told as the media is to stand still, as it no longer is, and as it waits for
   * the candidate to play it.
   */
  readonly noteStill?: () => void;
}

/** The components of media, while their code loads. */
const LOADING =
  ":is(provatia-media-interaction, provatia-media-start, provatia-volume-control):not(:defined)";

/** The components that a question drawn anew keeps. */
const KEPT = "provatia-media-interaction, provatia-recording-interaction";

/** What names the files of `media`, whatever the grants of their URLs. */
function filesOf(media: HTMLMediaElement): string {
  return withoutGrants(
    [media, ...media.querySelectorAll("source")]
      .map((holding) => holding.getAttribute("src"))
      .join(),
  );
}

/** What `media` stands in, from the inside out, as in a feedback or in none. */
function placeOf(media: HTMLMediaElement): string {
  const around: string[] = [];
  for (
    let holding = media.parentElement;
    holding !== null;
    holding = holding.parentElement
  ) {
    around.push(`${holding.localName}.${holding.className}`);
  }
  return around.join();
}

/** `media` of a question's text, and the controls that stand after it. */
function withControls(media: HTMLMediaElement): Element[] {
  const group: Element[] = [media];
  let next = media.nextElementSibling;
  while (next?.matches("provatia-volume-control, provatia-media-start")) {
    group.push(next);
    next = next.nextElementSibling;
  }
  return group;
}

/** The prompt of `interaction`, and all of it but that, as one text each. */
function partsOf(interaction: Element): readonly [string, string] {
  const rest = interaction.cloneNode(true) as Element;
  const prompt = rest.querySelector(":scope > qti-prompt");
  prompt?.remove();
  return [
    withoutGrants(prompt?.outerHTML ?? ""),
    withoutGrants(rest.outerHTML),
  ];
}

/**
 * The audio and the videos of one question, or of one feedback, wherever they
 * stand in it: when they may sound, and what waits until they have been heard.
 *
 * They stand still while a client has the attempt suspended, while the dialog
 * of a feedback lies over the page, or that which they stand in is closed, and
 * while they are out of the page, as at a break; nothing plays them then. After
 * it they go on from where they stood, by their control, or by themselves where
 * none pauses them and no support has them wait (`specs/player/rendering`
 * "Media while the attempt stands still"). A question that is drawn
 * anew, as with a hint, keeps them, and they play on.
 */
export class ItemMedia implements ReactiveController {
  static readonly #of = new WeakMap<Element, ItemMedia>();

  readonly #host: ContentHost;
  /** The media whose controls are in the page. */
  readonly #playing = new Map<HTMLMediaElement, Playing>();
  /** What has been in the page, what has been let go on, and what has ended. */
  readonly #known = new WeakSet<HTMLMediaElement>();
  readonly #begun = new WeakSet<HTMLMediaElement>();
  readonly #heard = new WeakSet<HTMLMediaElement>();
  /** What waits for the browser's answer for the microphone. */
  readonly #unanswered = new WeakSet<HTMLMediaElement>();
  /** What a support has wait for the candidate to play it. */
  readonly #held = new WeakSet<HTMLMediaElement>();
  /** What drawing the question anew has just taken out of the page. */
  readonly #left = new Set<HTMLMediaElement>();
  #wasStill: boolean;
  /** The body of the question in the page, and what it was drawn with. */
  #body: Element | null = null;
  #drawnWith: readonly unknown[] = [];
  #drawnContent: readonly unknown[] = [];
  #isMoving = false;
  #unfollow: (() => void) | undefined;

  private constructor(host: ContentHost) {
    this.#host = host;
    this.#wasStill = this.isStill;
    ItemMedia.#of.set(host, this);
    host.keepMedia = (drawn) => this.#keep(drawn);
    this.#noteBody();
    host.addController(this);
  }

  /** The media of what shows `element`, if a component of content does. */
  static around(element: Element): ItemMedia | undefined {
    let root = element.getRootNode();
    while (root instanceof ShadowRoot) {
      const { host } = root;
      if ("suspended" in host) {
        return this.#of.get(host) ?? new ItemMedia(host as ContentHost);
      }
      root = host.getRootNode();
    }
    return undefined;
  }

  hostConnected(): void {
    this.#unfollow = followCover(() => this.hostUpdated());
  }

  hostDisconnected(): void {
    this.#unfollow?.();
  }

  hostUpdated(): void {
    this.#noteBody();
    const { isStill } = this;
    if (isStill === this.#wasStill) {
      return;
    }
    this.#wasStill = isStill;
    for (const [media, { noteStill }] of this.#playing) {
      if (isStill) {
        media.pause();
      } else {
        this.#goOn(media);
      }
      noteStill?.();
    }
  }

  /** Whether the media stands still, and nothing plays it. */
  get isStill(): boolean {
    return this.#host.suspended || isCovered(this.#host);
  }

  /**
   * Whether the question is about to be drawn anew, as with a hint, which keeps
   * the components of {@link KEPT}.
   */
  get isRedrawn(): boolean {
    return (
      this.#host.isUpdatePending &&
      this.#isSameQuestion &&
      isContentChanged(this.#content, this.#drawnContent)
    );
  }

  /** Whether they are being taken from the question in the page to that. */
  get isMoving(): boolean {
    return this.#isMoving;
  }

  /**
   * Where the media stands that starts by itself, or would, and has not been
   * heard yet; `undefined` where none is left.
   */
  get awaited(): string | undefined {
    const places = [...this.#playing.keys()].flatMap(
      (media) => this.#awaitedAt(media) ?? [],
    );
    // One whose code still loads has not started.
    const isLoading = [...this.#host.renderRoot.querySelectorAll("*")].some(
      ({ shadowRoot }) =>
        [
          ...(shadowRoot?.querySelectorAll<Element & { startsAlone?: boolean }>(
            LOADING,
          ) ?? []),
          // That of the volume says whether its media starts by itself.
        ].some(({ startsAlone }) => startsAlone !== false),
    );
    return isLoading || places.length > 0 ? places.join() : undefined;
  }

  /** Whether some of that waits for the candidate to play it. */
  get isHeld(): boolean {
    return [...this.#playing.keys()].some(
      (media) => this.#held.has(media) && this.#awaitedAt(media) !== undefined,
    );
  }

  /** Follows `media`, which is in the page now, and plays as `playing` says. */
  follow(media: HTMLMediaElement, playing: Playing = {}): void {
    if (!this.#known.has(media)) {
      if (this.#putBack(media)) {
        return;
      }
      this.#listen(media);
    }
    this.#left.delete(media);
    this.#playing.set(media, { ...this.#playing.get(media), ...playing });
    if (this.isStill) {
      media.pause();
      playing.noteStill?.();
    }
    if (playing.goOn === undefined) {
      return;
    }
    const goOn = () => this.#goOn(media);
    if (this.#begun.has(media)) {
      // After the update of the item now under way, which may ask for this
      // code to renew the media's asset URL.
      setTimeout(() => {
        import("./asset-renewal.js").then(goOn, goOn);
      });
      return;
    }
    this.#begun.add(media);
    const answered = microphoneAnswered(media);
    if (answered === undefined) {
      goOn();
      return;
    }
    // The browser starts it as soon as it can, maybe before this code came.
    media.autoplay = false;
    media.pause();
    media.currentTime = 0;
    this.#unanswered.add(media);
    void answered.then(() => {
      this.#unanswered.delete(media);
      goOn();
    });
  }

  /** Follows `media` no more, which has left the page. */
  leave(media: HTMLMediaElement): void {
    this.#playing.delete(media);
    if (this.#known.has(media) && this.#isSameQuestion) {
      this.#left.add(media);
      // What is drawn anew is in the page within the same task.
      setTimeout(() => this.#left.delete(media));
    }
  }

  #listen(media: HTMLMediaElement): void {
    this.#known.add(media);
    media.addEventListener("play", () => {
      if (this.isStill || !this.#playing.has(media)) {
        media.pause();
      }
    });
    media.addEventListener("playing", () => this.#held.delete(media));
    media.addEventListener("ended", () => this.#heard.add(media));
    media.addEventListener("seeking", () => {
      // Media that repeats itself never ends, and goes back to its start.
      if (media.loop && media.currentTime < 1 && !this.#unanswered.has(media)) {
        this.#heard.add(media);
      }
    });
  }

  /**
   * Plays `media` where it does so by itself, or has it wait for the candidate
   * where a support asks for that.
   */
  #goOn(media: HTMLMediaElement): void {
    const { goOn, noteStill } = this.#playing.get(media) ?? {};
    if (
      goOn === undefined ||
      this.isStill ||
      this.#unanswered.has(media) ||
      media.ended ||
      !(media.paused || hasFailed(media))
    ) {
      return;
    }
    if (holdsRecordings(this.#host.supports)) {
      this.#held.add(media);
      noteStill?.();
    } else {
      goOn();
    }
  }

  #awaitedAt(media: HTMLMediaElement): number | undefined {
    const { goOn, awaitedAt } = this.#playing.get(media) ?? {};
    if (awaitedAt !== undefined) {
      return awaitedAt();
    }
    return goOn === undefined || this.#heard.has(media)
      ? undefined
      : media.currentTime;
  }

  /** What the question holds. */
  get #content(): readonly unknown[] {
    const { markup, stimuli, rubricBlocks, catalogCards } = this.#host;
    return [markup, stimuli, rubricBlocks, catalogCards];
  }

  /** What the question is drawn with, besides that. */
  get #drawing(): readonly unknown[] {
    const { itemKey, locale, supports } = this.#host;
    return [itemKey, locale, supports.document];
  }

  /**
   * Whether the question that the host is given is the one in the page, by its
   * key, as after a submission that leaves it open.
   */
  get #isSameQuestion(): boolean {
    return (
      this.#host.itemKey !== undefined &&
      this.#drawing.every((value, index) => value === this.#drawnWith[index])
    );
  }

  #noteBody(): void {
    const body = this.#host.renderRoot.querySelector('[part="body"]');
    if (body !== this.#body) {
      const root = body?.shadowRoot;
      if (root && this.#isSameQuestion) {
        // What it has kept names its files by the grants of the one before.
        renewAssets(root, this.#content);
      }
      this.#body = body;
      this.#drawnWith = this.#drawing;
    }
    this.#drawnContent = this.#content;
  }

  /**
   * Puts the media that the question had for `media`, which is drawn anew, back
   * in its place, with its controls; and returns whether there was any. A
   * feedback that comes with the same file has media of its own.
   */
  #putBack(media: HTMLMediaElement): boolean {
    const left = [...this.#left].find(
      (left) =>
        filesOf(left) === filesOf(media) && placeOf(left) === placeOf(media),
    );
    if (left === undefined || media.closest(KEPT) !== null) {
      return false;
    }
    this.#left.delete(left);
    const kept = withControls(left);
    media.autoplay = false;
    withControls(media).forEach((drawn, index) => {
      drawn.replaceWith(...kept.slice(index, index + 1));
    });
    return true;
  }

  /**
   * Puts each component of {@link KEPT} of the question in the page into
   * `drawn`, where the same question has it still, in the words that its prompt
   * has now.
   */
  #keep(drawn: ShadowRoot | undefined): void {
    if (drawn === undefined || !this.#isSameQuestion) {
      return;
    }
    const kept = [
      ...(this.#body?.shadowRoot?.querySelectorAll<InteractionComponent>(
        KEPT,
      ) ?? []),
    ];
    for (const fresh of drawn.querySelectorAll<InteractionComponent>(KEPT)) {
      const { interaction, context } = fresh;
      const [prompt, rest] = partsOf(interaction);
      const component = kept.find(
        ({ interaction }) => partsOf(interaction)[1] === rest,
      );
      if (component === undefined) {
        continue;
      }
      for (const card of component.querySelectorAll(
        "[data-provatia-card], [data-support]",
      )) {
        // The question drawn anew has its own.
        card.remove();
      }
      if (partsOf(component.interaction)[0] !== prompt) {
        const words = interaction.querySelector(":scope > qti-prompt");
        component
          .querySelector(':scope > [slot="prompt"]')
          ?.replaceChildren(
            ...[words && context.renderElement(words)].filter((node) => !!node),
          );
      }
      component.interaction = interaction;
      component.context = context;
      this.#isMoving = true;
      fresh.replaceWith(component);
      this.#isMoving = false;
    }
  }
}
