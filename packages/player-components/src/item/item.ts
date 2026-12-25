import { asError, type Highlight } from "@provatia/attempt-controller";
import type {
  CatalogCard,
  ItemKey,
  ItemView,
  QtiValue,
  ResponseConstraint,
  ResponseId,
} from "@provatia/kernel-client";
import { NOTICE } from "@provatia/tokens/parts/notice";
import { css, html, nothing, type PropertyValues } from "lit";

import {
  type ActiveSupports,
  NO_SUPPORTS,
  readAloudElement,
} from "../accessibility/active-supports.js";
import { AppliedPresentation } from "../accessibility/applied-presentation.js";
import {
  type CardRoot,
  DocumentCards,
} from "../accessibility/card-documents.js";
import type { LineReader } from "../accessibility/line-reader.js";
import type { ReadAloudControl } from "../accessibility/read-aloud-control.js";
import {
  supportedVariant,
  VariantOverride,
} from "../accessibility/theme-variant.js";
import {
  contentChange,
  isContentChanged,
  loadImagesAgain,
  renewAssets,
} from "./content-changes.js";
import { CONTENT_STYLES } from "./content-document.js";
import { defaultRegistry } from "./default-registry.js";
import type { FinalAnswer } from "./final-answer.js";
import type { Highlights } from "../highlights/highlights.js";
import { loadLaterComponents } from "../later-components-loading.js";
import {
  MediaPlayedEvent,
  RenderingFailedEvent,
  ResponseChangedEvent,
} from "../events.js";
import type {
  InteractionComponent,
  ItemStatus,
  PortableCustomInteractionComponent,
} from "../interactions/renderer.js";
import { heldFor, isSame } from "../interactions/values.js";
import {
  cardDocuments,
  componentsRendered,
  contentRoots,
  type FeedbackPart,
  framedComponents,
  type ItemRendering,
  NOTHING_SHOWN,
  portableComponents,
  renderItem,
  type StimulusRegion,
} from "./item-rendering.js";
import type { Registry } from "./registry.js";
import { LocalizedElement } from "../localized-element.js";

/**
 * The constraints of a response the kernel named none of: one list for
 * every such response, so that an interaction is given the same list at
 * each update and keeps hidden the messages the candidate's change hid.
 */
const NONE_BROKEN: readonly ResponseConstraint[] = [];

/** What a host gives the item renderer to show, which holds asset URLs. */
const CONTENT = ["markup", "stimuli", "rubricBlocks", "catalogCards"] as const;

/**
 * The item renderer: presents one item from its QTI markup, as the kernel's
 * candidate view gives it, with the responses recorded so far, the shared
 * stimuli it references beside it, and the rubric blocks that apply at its
 * position above it. A stimulus that the next item references too stays in
 * place, its media playing. The item's body is a region labelled by the item's title,
 * which the QTI 3.0.1 information model lets a delivery system reveal to
 * candidates (section 4.1.2). Stylesheets the item declares apply to its
 * content and to nothing outside it, the item renderer's own controls
 * included, since the body and the modal feedback a read-only item shows
 * are each held with them in a shadow root of their own; those of a
 * stimulus, a modal feedback, or a rubric block apply to that alone.
 * The feedback blocks and inline feedback of the item as presented are shown
 * where the item places them, and its modal feedback by a
 * `<provatia-modal-feedback>`, whose parts `feedback` and `feedback-close`
 * it exports: a modal dialog that opens once the item is shown and that the
 * candidate closes to continue, unless `showsModalFeedback` is false, as
 * where the host shows that dialog itself. Each response the candidate
 * gives is dispatched as a `ResponseChangedEvent`, and each play of a media
 * interaction as a `MediaPlayedEvent`, which bubble out of the renderer
 * naming the key of the item shown when the interaction reported it. While
 * `readOnly` is true, as in a review, the item takes no input: each
 * interaction is told it is read-only and refuses input through its
 * controls' own states and handlers, which keep its content focusable and
 * perceivable, and the modal feedback is shown after the item's body
 * instead of in a dialog. Where something of the item did not load, as the
 * code of an interaction without a connection, the part `unloaded` says so
 * and offers to try again.
 *
 * @example
 * ```ts
 * import type { ItemView } from "@provatia/kernel-client";
 * import type { ProvatiaItem } from "@provatia/player-components";
 *
 * declare const item: ProvatiaItem;
 * declare const view: ItemView;
 *
 * // Shows the item the kernel presented, and each response as it is given.
 * item.markup = view.markup;
 * item.stimuli = view.stimuli;
 * item.rubricBlocks = view.rubric_blocks;
 * item.responses = view.responses;
 * item.addEventListener("provatia-response-changed", (event) => {
 *   item.responses = { ...item.responses, [event.identifier]: event.value };
 * });
 * ```
 */
export class ProvatiaItem extends LocalizedElement {
  static override properties = {
    markup: { attribute: false },
    itemKey: { attribute: false },
    stimuli: { attribute: false, hasChanged: isContentChanged },
    rubricBlocks: { attribute: false, hasChanged: isContentChanged },
    catalogCards: { attribute: false, hasChanged: isContentChanged },
    responses: { attribute: false },
    brokenConstraints: { attribute: false },
    states: { attribute: false },
    portableCustomInteractions: { attribute: false },
    status: { attribute: false },
    finalOnceChosen: { attribute: false },
    answered: { attribute: false },
    readOnly: { attribute: false },
    highlights: { attribute: false },
    supports: { attribute: false },
    showsModalFeedback: { attribute: false },
    base: { attribute: false },
    registry: { attribute: false },
  };

  static override styles = [
    CONTENT_STYLES,
    NOTICE,
    css`
      :host {
        position: relative;
        display: block;
        background: var(--provatia-semantic-color-surface-default);
        color: var(--provatia-semantic-color-text-default);
        /* A second tap soon after a first is a tap of its own, not a
           request to zoom, which would swallow it: a candidate selects
           choices in quick succession. Pinch zoom stays, as manipulation
           keeps it. */
        touch-action: manipulation;
        font-family: var(--provatia-semantic-font-family-body);
        font-size: var(--provatia-semantic-font-size-body);
        line-height: var(--provatia-semantic-font-line-height-body);
      }
      [part="read-aloud"],
      [part="unloaded"],
      [part="rubric-blocks"] {
        margin-block-end: var(--provatia-semantic-space-gap-large);
      }
      :host(:focus) {
        outline: none;
      }
      /* What content lays over the question, by its own styles, stays beneath
         the controls. */
      .layout,
      [part="rubric-blocks"],
      [part="feedback"] {
        isolation: isolate;
      }
      [part="read-aloud"],
      [part="unloaded"],
      [part="final-answer"] {
        position: relative;
        z-index: 1;
      }
      .layout {
        display: flex;
        flex-wrap: wrap;
        gap: var(--provatia-semantic-space-gap-large);
      }
      /* Each column is as wide as the narrowest screen the player serves,
         or takes the whole width where two do not fit side by side. */
      [part="stimuli"],
      [part="body"] {
        flex: 1 1 var(--provatia-semantic-size-column);
        min-width: 0;
      }
      [part="feedback"] {
        display: flex;
        flex-direction: column;
        gap: var(--provatia-semantic-space-gap-medium);
        margin-block-start: var(--provatia-semantic-space-gap-large);
        padding: var(--provatia-semantic-space-inset-region);
        border: var(--provatia-semantic-size-border-default) solid
          var(--provatia-semantic-color-border-subtle);
        border-radius: var(--provatia-semantic-radius-control);
        background: var(--provatia-semantic-color-surface-sunken);
        color: var(--provatia-semantic-color-text-default);
      }
      [part="line-reader-overlay"],
      [part="line-reader-screen-overlay"] {
        position: absolute;
        inset: 0;
        width: 100%;
        height: 100%;
        overflow: visible;
        z-index: 1;
        pointer-events: none;
      }
      [part="line-reader-overlay"] {
        mix-blend-mode: multiply;
      }
      [part="line-reader-screen-overlay"] {
        mix-blend-mode: screen;
      }
      [part="line-reader"] {
        fill: var(--provatia-semantic-color-line-reader);
      }
      [part="line-reader-screen"] {
        fill: var(--provatia-semantic-color-line-reader-screen);
      }
    `,
  ];

  /**
   * The item's markup: a `qti-assessment-item` document. Nothing is shown
   * until it and {@link ProvatiaItem.base} are set.
   */
  declare markup: string | undefined;

  /**
   * The item's key, as the item view gives it, if the host gives it: the
   * item renderer renders an item of another key again, though its markup
   * is the same, as that of an item document a test references twice, so
   * that its interactions start anew.
   */
  declare itemKey: ItemKey | undefined;

  /**
   * The shared stimuli the item references, in the order of its references,
   * shown beside the item: before it in the reading order, and above it
   * where two columns do not fit.
   */
  declare stimuli: ItemView["stimuli"];

  /**
   * The rubric blocks that apply at the item's position, each a
   * `qti-rubric-block` element, shown above the item in their order.
   */
  declare rubricBlocks: readonly string[];

  /**
   * The catalog cards of the item, its stimuli, and its rubric blocks that
   * the candidate's PNP document selects, as the item view gives them,
   * each presented at the elements that refer to its catalog while the
   * supports turn its support on; none unless the host gives them.
   */
  declare catalogCards: readonly CatalogCard[];

  /** The responses recorded so far, by response identifier. */
  declare responses: Readonly<Record<ResponseId, QtiValue>>;

  /**
   * The constraints the kernel last named of each response when it refused
   * the item's submission, by response identifier, which the interaction
   * bound to the response shows the message of until the candidate changes
   * it; none unless the host gives them.
   */
  declare brokenConstraints: Readonly<
    Record<ResponseId, readonly ResponseConstraint[]>
  >;

  /** Whether the item takes no response, as in a review. */
  declare readOnly: boolean;
  /**
   * The candidate's highlights, each shown where its region is, the item's
   * body or a shared stimulus shown, with its note where the supports turn
   * `note-taking-on-screen` on; none unless the host gives them. The
   * candidate's changes are asked for with a `HighlightTextEvent` and a
   * `ChangeHighlightEvent`.
   */
  declare highlights: readonly Highlight[];

  /**
   * The supports turned on for the candidate, with the parameters the
   * candidate's PNP document gives them, which select the catalog cards
   * shown and the presentation of the content: magnification, the text's
   * appearance and spacing, the variant of the theme for high contrast and
   * inverted polarity, one column, and the captions of each video; none
   * unless the host gives them.
   */
  declare supports: ActiveSupports;

  /**
   * Whether the item renderer shows the item's modal feedback, true unless
   * the host shows it with a `<provatia-modal-feedback>` of its own, as the
   * complete player does in its `dialogs` region.
   */
  declare showsModalFeedback: boolean;

  /**
   * The states the item's portable custom interactions reported so far, by
   * the response each is bound to, which each is constructed with: the
   * `state` the item view gives each, with any reported since.
   */
  declare states: Readonly<Record<ResponseId, string>>;

  /**
   * What the item view gives each portable custom interaction of the item,
   * which runs from the modules it names.
   */
  declare portableCustomInteractions: ItemView["portable_custom_interactions"];

  /**
   * The status of the item, `interacting` unless the host gives another,
   * which its portable custom interactions are told; `interacting` is
   * told as `closed` while the item is read-only.
   */
  declare status: ItemStatus;

  /**
   * Whether the first option the candidate chooses is the item's final
   * answer, as the item view's `answer_final_once_chosen` says: a choice is
   * given once the candidate confirms it, by the code of `final-answer.js`,
   * which loads with the first such item.
   */
  declare finalOnceChosen: boolean;

  /**
   * Whether the candidate has answered the item, which is then final where
   * {@link ProvatiaItem.finalOnceChosen}: a response that holds only the
   * default its author gave it is no answer.
   */
  declare answered: boolean;

  /**
   * The kernel's base URL, against which the path-absolute asset URLs of
   * the markup resolve.
   */
  declare base: string | undefined;

  /** The renderers of the item's content. */
  declare registry: Registry;

  #rendering: ItemRendering = NOTHING_SHOWN;
  /** Whether something of the rendering shown did not load. */
  #isUnloaded = false;
  /**
   * The rendering that stays until its portable custom interactions have
   * completed, which what the host gives since is not for.
   */
  #leaving: ItemRendering | undefined;
  /**
   * The supports whose presentation the item renderer last applied, and the
   * rendering it applied it to.
   */
  #presented:
    | {
        readonly supports: ActiveSupports;
        readonly rendering: ItemRendering;
      }
    | undefined;
  /**
   * Settles once the presentation last applied is shown, its code loaded,
   * or failed to load, which a `RenderingFailedEvent` reports.
   */
  #presenting: Promise<void> = Promise.resolve();
  /** The variant of the theme the supports name on the item renderer. */
  readonly #variant = new VariantOverride(this);
  /** The presentation the supports ask of the item renderer's content. */
  readonly #presentation = new AppliedPresentation(this);
  /**
   * Reads aloud the rubric blocks, the stimuli, the body, and the modal
   * feedback shown after it, in turn, once the supports have turned that on
   * and its code has loaded.
   */
  #readAloud: ReadAloudControl | undefined;
  /** The highlights, once their code is asked for. */
  #highlights: Promise<Highlights> | undefined;
  /** The confirmation of a final answer, once its code has loaded. */
  #finalAnswer: FinalAnswer | undefined;
  #finalAnswerLoad: Promise<void> | undefined;
  /** The loading of what shows modal feedback, once some is to be shown. */
  #feedbackLoad: Promise<unknown> | undefined;
  /** Settles once the highlights last asked for are shown. */
  #highlightsShown: Promise<unknown> = Promise.resolve();
  /** Aborted as the item renderer leaves the page. */
  #connection = new AbortController();
  /** The line reader, while the supports turn it on. */
  #lineReader: LineReader | undefined;
  /** The catalog cards of each stimulus region, by the region. */
  readonly #keptCards = new WeakMap<StimulusRegion, DocumentCards>();
  /**
   * What the rendering shown was rendered with, which a later rendering
   * keeps its stimuli by where it is the same.
   */
  #renderedWith: readonly unknown[] = [];
  /**
   * The catalog cards of the rendering shown, the rendering, and the part of
   * its modal feedback, once built, whose cards are among them.
   */
  #cards:
    | {
        readonly rendering: ItemRendering;
        readonly feedback: FeedbackPart | undefined;
        readonly cards: readonly DocumentCards[];
      }
    | undefined;
  /** The key of the item the rendering shows. */
  #renderedKey: ItemKey | undefined;
  /**
   * Settles once the portable custom interactions of the rendering shown
   * have been told they are removed, and the rendering that replaces it is
   * shown.
   */
  #replacement: Promise<void> = Promise.resolve();
  /**
   * Advanced by every replacement asked for: a replacement whose count has
   * moved on by the time its interactions are told shows nothing.
   */
  #replacements = 0;

  constructor() {
    super();
    this.markup = undefined;
    this.itemKey = undefined;
    this.stimuli = [];
    this.rubricBlocks = [];
    this.catalogCards = [];
    this.responses = {};
    this.brokenConstraints = {};
    this.states = {};
    this.portableCustomInteractions = [];
    this.status = "interacting";
    this.finalOnceChosen = false;
    this.answered = false;
    this.readOnly = false;
    this.highlights = [];
    this.supports = NO_SUPPORTS;
    this.showsModalFeedback = true;
    this.base = undefined;
    this.registry = defaultRegistry;
    // On the host, before any listener of the page, so that a response
    // reported while the rendering of an item stays for its portable custom
    // interactions to complete is given for that item, and not for the
    // next one the host has already given.
    for (const type of [
      ResponseChangedEvent.type,
      MediaPlayedEvent.type,
    ] as const) {
      this.addEventListener(type, (event) => {
        event.item = this.#renderedKey;
      });
    }
  }

  /**
   * The title of the item shown, by which the candidate knows it, as the
   * item's `title` declares it; `undefined` while no markup is shown.
   */
  get itemTitle(): string | undefined {
    return this.#rendering.title;
  }

  /**
   * Resolves whether the response of each portable custom interaction of
   * the item is valid, or cannot be told invalid, as the interaction
   * reports it; each interaction whose response is not shows why.
   *
   * @example
   * ```ts
   * import type { ProvatiaItem } from "@provatia/player-components";
   *
   * declare const item: ProvatiaItem;
   *
   * // Submits the item only once its interactions report valid responses.
   * if (await item.reportValidity()) {
   *   console.log("submitting");
   * }
   * ```
   */
  async reportValidity(): Promise<boolean> {
    const validities = await Promise.all(
      portableComponents(this.#rendering).map((component) =>
        component.reportValidity(),
      ),
    );
    return validities.every(Boolean);
  }

  /**
   * Has each interaction of the item report its response where it changed
   * since it was last reported, as text the candidate is typing, or a
   * response or state a portable custom interaction changed without
   * telling: as a host does before the candidate leaves the item; resolves
   * once each has, or has had the time to.
   *
   * @example
   * ```ts
   * import type { ProvatiaItem } from "@provatia/player-components";
   *
   * declare const item: ProvatiaItem;
   *
   * // Text the candidate has just typed is reported first.
   * await item.readResponses();
   * console.log("moving to the next item");
   * ```
   */
  async readResponses(): Promise<void> {
    await Promise.all(
      this.#rendering.interactions.map(async (component) => {
        await component.readResponse?.();
      }),
    );
  }

  /** Whether an interaction of the item records the candidate now. */
  get isRecording(): boolean {
    return portableComponents(this.#rendering).some(
      ({ isRecording }) => isRecording === true,
    );
  }

  /**
   * Ends the recording of each interaction that records the candidate now, as
   * a host does before a break, and resolves once what was recorded is
   * reported as its response, that of a recording already ending too.
   *
   * @example
   * ```ts
   * import type { ProvatiaItem } from "@provatia/player-components";
   *
   * declare const item: ProvatiaItem;
   *
   * if (item.isRecording && confirm("End the recording?")) {
   *   await item.endRecording();
   * }
   * ```
   */
  async endRecording(): Promise<void> {
    await Promise.all(
      portableComponents(this.#rendering)
        // Only one that records says whether it does.
        .filter(({ isRecording }) => isRecording !== undefined)
        .map((component) =>
          component.isRecording === true
            ? component.complete()
            : component.readResponse(),
        ),
    );
  }

  /**
   * Asks again for what of the item failed to load, as a host does once the
   * connection is back: its images, and the code of its interactions, for
   * which the item is rendered again unless the candidate is at work in it.
   */
  loadAgain(): void {
    if (this.#isUnloaded && !this.matches(":focus-within")) {
      this.#retry();
      return;
    }
    for (const root of contentRoots(this.#rendering)) {
      loadImagesAgain(root);
    }
    for (const component of this.#rendering.interactions) {
      component.loadImageAgain?.();
    }
    // For the presentation that the supports ask for, where it failed to.
    this.requestUpdate();
  }

  /**
   * Highlights the text the candidate selected in the item's body or its
   * stimuli, or, where none is selected, lets them choose words there by
   * the keyboard, as the complete player's control "Highlight" does
   * (`specs/player/shell` "Highlights").
   */
  async highlight(): Promise<void> {
    (await this.#showHighlights())?.highlight();
  }

  override connectedCallback(): void {
    super.connectedCallback();
    this.#connection = new AbortController();
    const { signal } = this.#connection;
    // Text selected may be highlighted soon after, so the code that
    // highlights it starts loading.
    document.addEventListener(
      "selectionchange",
      () => {
        if (document.getSelection()?.isCollapsed === false) {
          void this.#showHighlights();
        }
      },
      { signal },
    );
    void this.#highlights?.then((highlights) => {
      highlights.listen(signal);
    });
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    this.#connection.abort();
    this.#reportDelayed();
    for (const component of portableComponents(this.#rendering)) {
      // What it has told of is reported before the call returns.
      void component.readResponse();
    }
  }

  protected override willUpdate(changed: PropertyValues<this>): void {
    const change = contentChange(this, changed, CONTENT);
    if (
      change === "renewed" &&
      framedComponents(this.#rendering).length === 0
    ) {
      for (const root of contentRoots(this.#rendering)) {
        renewAssets(
          root,
          CONTENT.map((name) => this[name]),
        );
      }
    } else if (change !== undefined) {
      // The frame of a portable custom interaction loads files by the grant
      // it was made with, so an item that holds one is rendered again.
      this.#replace();
    }
    if (this.finalOnceChosen && this.#finalAnswerLoad === undefined) {
      this.#finalAnswerLoad = import("./final-answer.js")
        .then(({ FinalAnswer }) => FinalAnswer.of(this))
        .then(
          (confirmation) => {
            this.#finalAnswer = confirmation;
            this.requestUpdate();
          },
          // Until its code loads, the item takes no choice; the next
          // update asks for it again.
          () => {
            this.#finalAnswerLoad = undefined;
          },
        );
    }
    if (
      this.#rendering.modalFeedback.isHeld &&
      this.showsModalFeedback &&
      !this.readOnly
    ) {
      this.#feedbackLoad ??= loadLaterComponents(this.locale).catch(
        (error: unknown) => {
          // The next update asks for it again.
          this.#feedbackLoad = undefined;
          this.dispatchEvent(new RenderingFailedEvent(asError(error)));
        },
      );
    }
    if (this.#leaving === this.#rendering) {
      return;
    }
    const isFinal =
      this.finalOnceChosen &&
      (this.#finalAnswer === undefined || this.#finalAnswer.isFinal);
    const portable = portableComponents(this.#rendering);
    const framed: readonly InteractionComponent[] = framedComponents(
      this.#rendering,
    );
    for (const component of this.#rendering.interactions) {
      const response =
        this.#finalAnswer?.waiting(component.responseIdentifier) ??
        heldFor(this.responses, component.responseIdentifier);
      // One retrieved again as it was, as with renewed asset URLs, changes
      // nothing that the candidate sees or types.
      if (!isSame(component.response, response)) {
        component.response = response;
      }
      component.brokenConstraints =
        heldFor(this.brokenConstraints, component.responseIdentifier) ??
        NONE_BROKEN;
      component.readOnly = this.readOnly;
      // A final answer locks the choice alone, so that a recording beside
      // it still plays.
      if ("isFinal" in component) {
        component.readOnly ||= isFinal;
        component.isFinal = isFinal && this.#finalAnswer !== undefined;
      }
      // A portable custom interaction in a frame is given the supports once
      // their presentation applies, which its frame takes from the page.
      if (!framed.includes(component)) {
        component.supports = this.supports;
      }
    }
    for (const component of portable) {
      component.portable = this.portableCustomInteractions.find(
        (portable) =>
          portable.response_identifier === component.responseIdentifier,
      );
      // The frame takes the candidate's input itself, and refuses it once
      // told that the item is closed.
      component.status =
        this.readOnly && this.status === "interacting" ? "closed" : this.status;
      component.state = heldFor(this.states, component.responseIdentifier);
    }
  }

  /**
   * Resolves once the item is rendered, the stylesheets of what it shows have
   * loaded or failed to, the component of each of its interactions is
   * defined and rendered, and its highlights are shown; rejects when the markup cannot be
   * shown or a module the item's renderers wait for fails to load, which a
   * `RenderingFailedEvent` reports; and, where the first option confirmed is
   * final, once the code of the confirmation has loaded.
   */
  protected override async getUpdateComplete(): Promise<boolean> {
    await super.getUpdateComplete();
    // A replacement an update begins shows its rendering in a later update.
    let awaited: Promise<void> | undefined;
    while (awaited !== this.#replacement) {
      awaited = this.#replacement;
      await awaited;
      await super.getUpdateComplete();
    }
    const rendering = this.#rendering;
    for (const shown of [rendering, rendering.modalFeedback.shown()]) {
      await shown?.loaded;
      await shown?.styled;
    }
    await componentsRendered(rendering);
    await this.#feedbackLoad;
    await this.renderRoot.querySelector("provatia-modal-feedback")
      ?.updateComplete;
    await this.#cardsShown();
    await this.#presenting;
    await this.#highlightsShown;
    await this.#finalAnswerLoad;
    // The controls whose code has loaded since are drawn too.
    return super.getUpdateComplete();
  }

  /**
   * Presents the catalog cards in the rendering once it is shown, and in
   * the part of its modal feedback once that is built, and shows each
   * while the supports turn its support on.
   */
  protected override updated(): void {
    const rendering = this.#rendering;
    const feedback = rendering.modalFeedback.shown();
    if (feedback !== undefined && this.#cards?.feedback !== feedback) {
      this.#tellUnloaded(rendering, feedback.loaded);
    }
    if (this.#cards?.rendering !== rendering) {
      this.#cards = {
        rendering,
        feedback,
        cards: [
          this.#cardsIn(
            rendering,
            cardDocuments(rendering).filter(
              ([, document]) => document.kind !== "stimulus",
            ),
          ),
          ...rendering.stimuli.map((stimulus, index) =>
            this.#stimulusCards(rendering, stimulus, index),
          ),
        ],
      };
    } else if (this.#cards.feedback !== feedback && feedback !== undefined) {
      // The part is built after the rendering was presented: its cards are
      // presented, and the presentation applied again reaches it.
      const added = this.#cardsIn(
        rendering,
        feedback.roots.map((root) => [root, { kind: "item" }]),
      );
      this.#cards = {
        rendering,
        feedback,
        cards: [...this.#cards.cards, added],
      };
      this.#presented = undefined;
    }
    for (const cards of this.#cards.cards) {
      cards.show(this.supports);
    }
    this.#present(rendering);
    if (this.highlights.length > 0 || this.#highlights !== undefined) {
      this.#highlightsShown = this.#showHighlights();
    }
  }

  /**
   * Shows the highlights in the rendering, once their code has loaded and the
   * rendering holds the text they are in, and gives them; a failure to load it is reported with a
   * `RenderingFailedEvent`, and the next update asks for it again.
   */
  async #showHighlights(): Promise<Highlights | undefined> {
    this.#highlights ??= import("../highlights/highlights.js").then(
      ({ Highlights }) => {
        const highlights = new Highlights(this, this.renderRoot as ShadowRoot);
        highlights.listen(this.#connection.signal);
        return highlights;
      },
      (error: unknown) => {
        this.#highlights = undefined;
        throw error;
      },
    );
    try {
      const highlights = await this.#highlights;
      const rendering = this.#rendering;
      await this.#isContentComplete(rendering);
      // The update that shows another shows the highlights there.
      if (rendering === this.#rendering) {
        await highlights.show(this, rendering, this.#renderedKey);
      }
      return highlights;
    } catch (error) {
      this.dispatchEvent(new RenderingFailedEvent(asError(error)));
      return undefined;
    }
  }

  /** Settles once the catalog cards last asked for show. */
  async #cardsShown(): Promise<void> {
    await Promise.all(this.#cards?.cards.map(({ shown }) => shown) ?? []);
  }

  /**
   * Applies to `rendering` the presentation the supports ask for, where it
   * shows another rendering or the supports changed: the host names the
   * variant of the theme they ask for, and, once the code of each support
   * turned on has loaded, the item renderer's own root and the root of
   * the body, the modal feedback, each stimulus, and each rubric block
   * take the presentation, with the captions of their videos, each portable
   * custom interaction is given the supports, whose frame takes the
   * presentation from the page around it, the line reader follows the
   * pointer and the focus while `line-reader` is on, and a control reads the
   * content aloud while `spoken` has the player do so. Code that fails to load
   * is reported with a `RenderingFailedEvent`.
   */
  #present(rendering: ItemRendering): void {
    const { supports } = this;
    if (
      this.#presented?.rendering === rendering &&
      this.#presented.supports === supports
    ) {
      return;
    }
    const presented = { supports, rendering };
    this.#presented = presented;
    this.#variant.apply(supportedVariant(supports));
    this.#presenting = this.#applyPresentation(presented).catch(
      (error: unknown) => {
        if (this.#presented === presented) {
          // The next update asks for it again.
          this.#presented = undefined;
          this.dispatchEvent(new RenderingFailedEvent(asError(error)));
        }
      },
    );
  }

  /**
   * Applies the presentation of `presented` once the code of its supports
   * has loaded, unless another has been asked for meanwhile, and the captions
   * of the videos of its catalog cards once those are presented.
   */
  async #applyPresentation(presented: {
    readonly supports: ActiveSupports;
    readonly rendering: ItemRendering;
  }): Promise<void> {
    const { supports, rendering } = presented;
    const { names } = supports;
    const apply = () =>
      this.#presentation.apply(
        supports,
        contentRoots(rendering),
        rendering.language,
      );
    const [isApplied, lineReader, readAloud] = await Promise.all([
      apply(),
      names.has("line-reader")
        ? import("../accessibility/line-reader.js")
        : undefined,
      readAloudElement(supports) === undefined
        ? undefined
        : import("../accessibility/read-aloud-control.js"),
    ]);
    if (!isApplied) {
      return;
    }
    if (readAloud !== undefined && this.#readAloud === undefined) {
      this.#readAloud = new readAloud.ReadAloudControl(this, () => {
        const { rubricBlocks, stimuli, body, modalFeedback } = this.#rendering;
        return [
          ...[
            ...rubricBlocks,
            ...stimuli.map(({ region }) => region),
            body,
          ].map((shown) => shown?.shadowRoot),
          ...(modalFeedback.shown()?.roots ?? []),
        ];
      });
      this.requestUpdate();
    }
    for (const component of portableComponents(rendering)) {
      component.supports = supports;
    }
    // The line it marked may be gone with the rendering before.
    this.#lineReader?.stop();
    this.#lineReader =
      lineReader === undefined
        ? undefined
        : new lineReader.LineReader(this, this.renderRoot as ShadowRoot);
    if (names.has("captions") || supports.document.prohibited.has("captions")) {
      await this.#cardsShown();
      if (this.#presented === presented) {
        await apply();
      }
    }
  }

  /**
   * The catalog cards of `stimulus`, the stimulus at `index` of
   * `rendering`, which stay with its region while a later item keeps it,
   * so that they are presented once.
   */
  #stimulusCards(
    rendering: ItemRendering,
    stimulus: StimulusRegion,
    index: number,
  ): DocumentCards {
    let cards = this.#keptCards.get(stimulus);
    if (cards === undefined) {
      cards = this.#cardsIn(
        rendering,
        [[stimulus.root, { kind: "stimulus", index }]],
        () => this.#rendering.stimuli.includes(stimulus),
      );
      this.#keptCards.set(stimulus, cards);
    }
    return cards;
  }

  /**
   * The catalog cards of `documents` in `rendering`, presented once its
   * interactions' components have rendered their content, at the elements
   * of each document's root that refer to a catalog, unless `isShown` says
   * that they have left by then.
   */
  #cardsIn(
    rendering: ItemRendering,
    documents: readonly CardRoot[],
    isShown = () => this.#rendering === rendering,
  ): DocumentCards {
    // An item of which a module fails to load shows no cards.
    return new DocumentCards(this, documents, isShown, () =>
      this.#isContentComplete(rendering),
    );
  }

  /**
   * Whether `rendering` holds all its content, once its formulas and the
   * components of its interactions have rendered theirs: false where a module
   * fails to load, which is reported as the rendering is shown.
   */
  async #isContentComplete(rendering: ItemRendering): Promise<boolean> {
    const rendered = componentsRendered(rendering);
    try {
      // A portable custom interaction is constructed after its component
      // is rendered, and may take as long as it likes.
      await (portableComponents(rendering).length === 0
        ? rendering.loaded
        : Promise.race([rendered, rendering.loaded]));
      await rendered;
      return true;
    } catch {
      return false;
    }
  }

  /**
   * Renders the markup with its stimuli and rubric blocks, keeping each
   * stimulus shown that the markup references at the same place, unless
   * the base URL, the registry, the locale, or the PNP document changed
   * (`specs/player/rendering` "Shared stimuli"). A failure to show them, or to load a module the renderers wait for, is reported
   * with a `RenderingFailedEvent` unless other markup has replaced them by
   * then, and rejects the update.
   */
  #show(): void {
    this.#readAloud?.stop();
    this.#isUnloaded = false;
    let rendering = NOTHING_SHOWN;
    const renderedWith = [
      this.base,
      this.registry,
      this.locale,
      this.supports.document,
    ];
    const kept = renderedWith.every(
      (value, index) => value === this.#renderedWith[index],
    )
      ? this.#rendering.stimuli
      : [];
    this.#renderedWith = renderedWith;
    if (this.markup !== undefined && this.base !== undefined) {
      try {
        rendering = renderItem(
          this.markup,
          this.stimuli,
          this.rubricBlocks,
          this.registry,
          new URL(this.base),
          this.locale,
          kept,
        );
      } catch (error) {
        rendering = {
          ...NOTHING_SHOWN,
          loaded: Promise.reject(asError(error)),
        };
      }
    }
    this.#rendering = rendering;
    this.#renderedKey = this.itemKey;
    this.#tellUnloaded(rendering, rendering.loaded);
  }

  /**
   * Says that part of `rendering` did not load, where `loaded` rejects while
   * it is shown, and reports it with a `RenderingFailedEvent`.
   */
  #tellUnloaded(rendering: ItemRendering, loaded: Promise<unknown>): void {
    loaded.catch((error: unknown) => {
      if (this.#rendering === rendering) {
        this.#isUnloaded = true;
        this.requestUpdate();
        this.dispatchEvent(new RenderingFailedEvent(asError(error)));
      }
    });
  }

  /** Renders the item again, which asks again for what did not load. */
  #retry(): void {
    this.#replace();
    this.requestUpdate();
  }

  /**
   * Renders the item again as the candidate asks for it, and gives the focus,
   * which the control pressed leaves with nothing, to the item, or to the
   * control where it did not load this time either.
   */
  async #retryAsked(): Promise<void> {
    this.#retry();
    // What did not load is reported as the rendering is shown.
    await this.updateComplete.catch(() => undefined);
    if (document.activeElement === document.body) {
      this.tabIndex = -1;
      (
        this.renderRoot.querySelector<HTMLElement>(
          '[part="unloaded"] button',
        ) ?? this
      ).focus();
    }
  }

  /**
   * Has the interactions of the rendering shown that delay their reports
   * make them before the rendering is removed, since an event dispatched in
   * it reaches the host no more afterwards. A portable custom interaction
   * reports as it completes.
   */
  #reportDelayed(): void {
    const portable = portableComponents(this.#rendering);
    for (const component of this.#rendering.interactions) {
      if (!portable.includes(component as PortableCustomInteractionComponent)) {
        // The report is made before the call returns, so nothing awaits it.
        void component.readResponse?.();
      }
    }
  }

  /**
   * Shows the markup with its stimuli and rubric blocks in place of the
   * rendering shown, once each portable custom interaction of that
   * rendering has been told it is removed, as section 3.7.12.7 of the QTI 3
   * Best Practices and Implementation Guide requires before an interaction
   * is unloaded; meanwhile the rendering stays, since removing a frame ends
   * the code that runs in it.
   */
  #replace(): void {
    this.#reportDelayed();
    const leaving = portableComponents(this.#rendering);
    if (leaving.length === 0) {
      this.#show();
      return;
    }
    this.#leaving = this.#rendering;
    this.#replacements += 1;
    const replacement = this.#replacements;
    this.#replacement = Promise.all(
      leaving.map((component) => component.complete()),
    ).then(() => {
      if (replacement === this.#replacements) {
        this.#show();
        this.requestUpdate();
      }
    });
  }

  protected override render() {
    const rendering = this.#rendering;
    const { language, strings } = this.locale;
    return html`
      ${
        this.#isUnloaded
          ? html`<div
              part="unloaded"
              class="provatia-notice"
              data-tone="error"
              role="alert"
              lang=${language}
            >
              <span>${strings.item.unloaded}</span>
              <button
                class="provatia-button"
                @click=${() => {
                  void this.#retryAsked();
                }}
              >
                ${strings.item.retry}
              </button>
            </div>`
          : nothing
      }
      ${
        rendering.body === undefined
          ? nothing
          : this.#readAloud?.button(strings.readAloud.start)
      }
      ${
        rendering.rubricBlocks.length === 0
          ? nothing
          : html`<div part="rubric-blocks">${rendering.rubricBlocks}</div>`
      }
      <div class="layout">
        ${
          rendering.stimuli.length === 0
            ? nothing
            : html`<div part="stimuli">
                ${rendering.stimuli.map(({ region }) => region)}
              </div>`
        }
        ${
          rendering.body ??
          html`<section part="body" class="qti-item-body"></section>`
        }
      </div>
      ${this.#finalAnswer?.template() ?? nothing}
      ${
        !rendering.modalFeedback.isHeld || !this.showsModalFeedback
          ? nothing
          : this.readOnly
            ? rendering.modalFeedback.part().part
            : html`<provatia-modal-feedback
                exportparts="feedback, feedback-close"
                .markup=${this.markup}
                .catalogCards=${this.catalogCards}
                .supports=${this.supports}
                .base=${this.base}
                .registry=${this.registry}
                .locale=${this.locale}
              ></provatia-modal-feedback>`
      }
    `;
  }
}

customElements.define("provatia-item", ProvatiaItem);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-item": ProvatiaItem;
  }
}
