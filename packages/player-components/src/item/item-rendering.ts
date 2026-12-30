import type { CatalogCard, ItemView } from "@provatia/kernel-client";
import { LitElement } from "lit";

import { type CardDocument, cardsOf } from "../accessibility/card-documents.js";
import { renewAssets, withoutGrants } from "../content/content-changes.js";
import { childrenNamed, qtiElement } from "../content/content-document.js";
import {
  type ContentPart,
  contentPart,
  type ContentSetting,
  loadPartAgain,
} from "../content/content-part.js";
import { copyLanguage } from "../content/html-subset.js";
import { responseDeclarations } from "../content/response-declaration.js";
import { booleanAttribute } from "../interactions/boolean-attribute.js";
import type {
  InteractionComponent,
  PortableCustomInteractionComponent,
} from "../interactions/renderer.js";

/** A part of what the item renderer shows, and the document it is of. */
export interface ItemPart extends ContentPart {
  readonly document: CardDocument;
}

/**
 * A stimulus or a rubric block of the test, which every item that shows it
 * takes as the candidate left it.
 */
export interface SharedPart extends ItemPart {
  /** The document, by its place among those of the item that shows it. */
  readonly document: {
    readonly kind: "stimulus" | "rubric_block";
    index: number;
  };
  /** Its markup and its catalog cards, without the grants of asset URLs. */
  readonly content: string;
}

/** What an item view gives the item renderer to show. */
export interface ItemContent {
  readonly markup: string;
  readonly stimuli: ItemView["stimuli"];
  readonly rubricBlocks: readonly string[];
  readonly catalogCards: readonly CatalogCard[];
}

/** What the item renderer shows. */
export interface ItemRendering {
  /** The region of the item's body. */
  readonly body: ItemPart | undefined;
  /** The language of the item's body, as the body or the item declares it. */
  readonly language: string | undefined;
  /** Whether the time spent on the item counts for its score. */
  readonly isTimeDependent: boolean;
  /** The regions of the shared stimuli. */
  readonly stimuli: readonly SharedPart[];
  readonly rubricBlocks: readonly SharedPart[];
  /**
   * Whether the item as presented holds modal feedback, and the parts that show
   * it, built at the first call to `parts`: only a read-only item shows it
   * itself, after its body. `shown` are the parts once built.
   */
  readonly modalFeedback: {
    readonly isHeld: boolean;
    readonly parts: () => readonly ItemPart[];
    readonly shown: () => readonly ItemPart[];
  };
  /** The components of the item's interactions. */
  readonly interactions: readonly InteractionComponent[];
  /** Those of its choice interactions. */
  readonly choices: readonly InteractionComponent[];
  /** Those of its portable custom interactions. */
  readonly portable: readonly PortableCustomInteractionComponent[];
  /** Why the markup cannot be shown, where it cannot. */
  readonly refusal?: Error;
}

/** The parts of feedback that is not shown: one list, told as the same. */
const NO_PARTS: readonly ItemPart[] = [];

/** What the item renderer shows before it has markup and a base URL. */
export const NOTHING_SHOWN: ItemRendering = {
  body: undefined,
  language: undefined,
  isTimeDependent: false,
  stimuli: [],
  rubricBlocks: [],
  modalFeedback: {
    isHeld: false,
    parts: () => NO_PARTS,
    shown: () => NO_PARTS,
  },
  interactions: [],
  choices: [],
  portable: [],
};

/**
 * The part `part` for the content of `holder`, an item or a stimulus, in the
 * language that `holder` declares.
 */
function partFor(part: string, holder: Element): HTMLElement {
  const host = document.createElement("div");
  host.setAttribute("part", part);
  copyLanguage(holder, host);
  return host;
}

/** The part of the stimulus whose markup is `markup`. */
function stimulusPart(markup: string, setting: ContentSetting): ContentPart {
  const stimulus = qtiElement(
    markup,
    "qti-assessment-stimulus",
    "a stimulus's markup",
  );
  return contentPart(
    partFor("stimulus", stimulus),
    childrenNamed(stimulus, "qti-stimulus-body"),
    [stimulus],
    setting,
  );
}

/**
 * The rubric block whose markup is `markup`, styled by the stylesheets it
 * declares: the rubric blocks the kernel returns are those of the test around
 * the item, which the item's stylesheets do not style.
 */
function rubricBlockPart(markup: string, setting: ContentSetting): ContentPart {
  const block = qtiElement(
    markup,
    "qti-rubric-block",
    "a rubric block's markup",
  );
  return contentPart(document.createElement("div"), [block], [block], setting);
}

/**
 * The parts showing `feedback`, modal feedback of `item`, each in the item's
 * language, styled by the item's stylesheets and after them by those it
 * declares itself.
 */
export function modalFeedbackParts(
  item: Element,
  feedback: readonly Element[],
  setting: ContentSetting,
): ItemPart[] {
  return feedback.map((shown) => {
    const host = document.createElement("div");
    copyLanguage(item, host);
    return {
      ...contentPart(host, [shown], [item, shown], setting),
      document: { kind: "item" },
    };
  });
}

/**
 * The rendering in `setting` of the item `markup` with its `stimuli` and
 * `rubricBlocks`. A part of `shared`, rendered in the same setting for an item
 * before, serves again where this one shows the same with the same cards, with
 * its new asset URLs for what it has still to load, so that its media goes on;
 * what of it did not load is asked for again. Each part that is new joins
 * `shared`.
 * Throws an `InvalidItemMarkupError` for markup it cannot show.
 */
export function renderItem(
  { markup, stimuli, rubricBlocks, catalogCards }: ItemContent,
  setting: ContentSetting,
  shared: Set<SharedPart>,
): ItemRendering {
  const item = qtiElement(markup, "qti-assessment-item", "the markup");
  const [body] = childrenNamed(item, "qti-item-body");
  const shown =
    body === undefined
      ? undefined
      : {
          ...contentPart(
            partFor("body", item),
            [body],
            [item],
            setting,
            responseDeclarations(item),
          ),
          document: { kind: "item" as const },
        };
  const feedback = childrenNamed(item, "qti-modal-feedback");
  let feedbackShown = NO_PARTS;
  // An item that references a stimulus twice shows it twice.
  const taken = new Set<SharedPart>();
  const sharedPart = (
    kind: SharedPart["document"]["kind"],
    markup: string,
    index: number,
    render: typeof stimulusPart,
  ): SharedPart => {
    const cards = cardsOf(catalogCards, { kind, index });
    const content = withoutGrants(
      JSON.stringify([
        markup,
        ...cards.map((card) => [card.catalog, card.card]),
      ]),
    );
    let part = [...shared].find(
      (part) =>
        part.document.kind === kind &&
        part.content === content &&
        !taken.has(part),
    );
    if (part === undefined) {
      part = { ...render(markup, setting), document: { kind, index }, content };
      shared.add(part);
    } else {
      part.document.index = index;
      renewAssets(part.root, [markup, cards]);
      loadPartAgain(part);
    }
    taken.add(part);
    return part;
  };
  const interactions = [
    ...(shown?.root.querySelectorAll<InteractionComponent>(
      "[data-response-identifier]",
    ) ?? []),
  ];
  // Told as the components are made: between the arrival of its code and its
  // first update, one of Lit's has no properties.
  const ofKind = (name: string) =>
    interactions.filter(({ interaction }) => interaction.localName === name);
  return {
    body: shown,
    language:
      body?.getAttribute("xml:lang") ??
      body?.getAttribute("lang") ??
      item.getAttribute("xml:lang") ??
      undefined,
    isTimeDependent: booleanAttribute(item, "time-dependent"),
    stimuli: stimuli.map(({ markup }, index) =>
      sharedPart("stimulus", markup, index, stimulusPart),
    ),
    rubricBlocks: rubricBlocks.map((markup, index) =>
      sharedPart("rubric_block", markup, index, rubricBlockPart),
    ),
    modalFeedback: {
      isHeld: feedback.length > 0,
      parts: () => {
        if (feedbackShown.length === 0) {
          feedbackShown = modalFeedbackParts(item, feedback, setting);
        }
        return feedbackShown;
      },
      shown: () => feedbackShown,
    },
    interactions,
    choices: ofKind("qti-choice-interaction"),
    portable: ofKind(
      "qti-portable-custom-interaction",
    ) as PortableCustomInteractionComponent[],
  };
}

/**
 * The parts `rendering` shows: the item's body and modal feedback, each
 * stimulus, and each rubric block.
 */
export function partsOf({
  body,
  modalFeedback,
  stimuli,
  rubricBlocks,
}: ItemRendering): ItemPart[] {
  return [
    ...(body === undefined ? [] : [body]),
    ...modalFeedback.shown(),
    ...stimuli,
    ...rubricBlocks,
  ];
}

/** The shadow root of each part `rendering` shows. */
export function contentRoots(rendering: ItemRendering): ShadowRoot[] {
  return partsOf(rendering).map(({ root }) => root);
}

/**
 * Resolves once the component of each interaction `rendering` shows is
 * defined and rendered, which renders the interaction's content as its
 * own children.
 */
export async function componentsRendered(
  rendering: ItemRendering,
): Promise<void> {
  await Promise.all(
    rendering.interactions.map(async (component) => {
      await customElements.whenDefined(component.localName);
      if (component instanceof LitElement) {
        await component.updateComplete;
      }
    }),
  );
}

/**
 * Resolves once `rendering` holds all its content, what the components of its
 * interactions render included, and rejects with the error of the first thing
 * it waits for that does not load.
 */
export async function contentLoaded(rendering: ItemRendering): Promise<void> {
  const settled = async () => {
    await Promise.all(partsOf(rendering).map((part) => part.rendering.loaded));
    await componentsRendered(rendering);
  };
  await settled();
  // What the components rendered may have waited for more.
  await settled();
}

/**
 * Those of the portable custom interactions of `rendering` whose code has
 * loaded: another has no answer yet, and none of the methods that ask for one.
 */
export function loadedPortable({
  portable,
}: ItemRendering): PortableCustomInteractionComponent[] {
  return portable.filter((component) => component.matches(":defined"));
}

/**
 * Those of the portable custom interactions of `rendering` that run in a frame,
 * as the player's own recording interaction does not.
 */
export function framedComponents({
  portable,
}: ItemRendering): readonly InteractionComponent[] {
  return portable.filter(
    ({ localName }) => localName === "provatia-portable-custom-interaction",
  );
}
