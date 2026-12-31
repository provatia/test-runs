import { asError } from "@provatia/attempt-controller";
import type { CatalogCard } from "@provatia/kernel-client";

import { RenderingFailedEvent } from "../events.js";
import type { Locale } from "../locales/locale.js";
import type { Registry, Rendering } from "../content/registry.js";
import type { ActiveSupports } from "./active-supports.js";
import type { CardPresentation } from "./catalog-cards.js";

/** The document of an item view whose content refers to a card's catalog. */
export type CardDocument = CatalogCard["document"];

/** Whether `one` and `other` name the same document of an item view. */
function isSameDocument(one: CardDocument, other: CardDocument): boolean {
  return (
    one.kind === other.kind &&
    ("index" in one ? one.index : undefined) ===
      ("index" in other ? other.index : undefined)
  );
}

/** The cards among `cards` whose catalogs `document` refers to. */
export function cardsOf(
  cards: readonly CatalogCard[],
  document: CardDocument,
): CatalogCard[] {
  return cards.filter((card) => isSameDocument(card.document, document));
}

/**
 * The root of the content a component shows of one document, where it shows
 * some, and the document.
 */
export type CardRoot = readonly [ParentNode | null | undefined, CardDocument];

/** A component that shows content with the catalog cards of its documents. */
export interface CardHost extends HTMLElement {
  readonly catalogCards: readonly CatalogCard[];
  readonly supports: ActiveSupports;
  readonly base: string | undefined;
  readonly registry: Registry;
  readonly locale: Locale;
}

/**
 * The catalog cards of a component, presented in the content it shows of
 * one or more documents once the candidate uses a support of one of them, so
 * that their code loads only then.
 */
export class DocumentCards {
  readonly #host: CardHost;
  readonly #roots: readonly CardRoot[];
  readonly #isShown: () => boolean;
  readonly #ready: () => Promise<boolean>;
  readonly #unloaded: (error: unknown) => void;
  /** The support each card names, once asked for. */
  #supports: readonly (string | null)[] | undefined;
  #presented: Promise<readonly CardPresentation[]> | undefined;
  /** Whether the cards last asked for could not be presented. */
  #hasFailed = false;
  /** The content of the cards presented. */
  readonly #renderings: Rendering[] = [];
  #shown: Promise<void> = Promise.resolve();

  /**
   * The cards of `host` in `roots`, presented once `ready` says that the
   * content is there, unless `isShown` says that it has been replaced by then.
   * `unloaded` hears of what does not load for those shown; without it, `host`
   * reports that with a `RenderingFailedEvent`.
   */
  constructor(
    host: CardHost,
    roots: readonly CardRoot[],
    isShown: () => boolean,
    ready: () => Promise<boolean> = () => Promise.resolve(true),
    unloaded: (error: unknown) => void = (error) =>
      host.dispatchEvent(new RenderingFailedEvent(asError(error))),
  ) {
    this.#host = host;
    this.#roots = roots;
    this.#isShown = isShown;
    this.#ready = ready;
    this.#unloaded = (error) => {
      if (isShown()) {
        unloaded(error);
      }
    };
  }

  /** Settles once the cards last asked for show. */
  get shown(): Promise<void> {
    return this.#shown;
  }

  /**
   * Shows each card while `supports` turns its support on, and hides the
   * others.
   */
  show(supports: ActiveSupports): void {
    if (this.#presented === undefined && !this.#areUsed(supports)) {
      return;
    }
    this.#presented ??= this.#present();
    this.#shown = this.#presented.then((cards) => {
      for (const card of cards) {
        card.show(supports);
      }
    });
  }

  /**
   * Asks again for what of the cards did not load, and, with the next
   * {@link show}, for the cards that could not be presented.
   */
  loadAgain(): void {
    if (this.#hasFailed) {
      this.#hasFailed = false;
      this.#presented = undefined;
    }
    for (const rendering of this.#renderings) {
      rendering.loadAgain();
    }
  }

  /**
   * Whether `supports` turns on the support of a card of the documents, or
   * any where a card names none, whose fault presenting it reports.
   */
  #areUsed({ names }: ActiveSupports): boolean {
    if (names.size === 0) {
      return false;
    }
    this.#supports ??= this.#roots
      .flatMap(([, document]) => cardsOf(this.#host.catalogCards, document))
      .map(({ card }) =>
        new DOMParser()
          .parseFromString(card, "application/xml")
          .documentElement.getAttribute("support"),
      );
    return this.#supports.some(
      (support) => support === null || names.has(support),
    );
  }

  /** Renders `content`, of a card, whose URLs resolve against `base`. */
  #render(content: Iterable<Node>, base: URL): Node {
    const { registry, locale } = this.#host;
    const rendering = registry.render(
      content,
      base,
      new Map(),
      locale,
      this.#unloaded,
    );
    this.#renderings.push(rendering);
    return rendering.content;
  }

  /** Presents the cards at the elements that refer to their catalogs. */
  async #present(): Promise<readonly CardPresentation[]> {
    const host = this.#host;
    if (!(await this.#ready())) {
      // Asked for again once the content is.
      this.#presented = undefined;
      return [];
    }
    try {
      const { cardContext, presentCards } = await import("./catalog-cards.js");
      const context = await cardContext(host, (content, base) =>
        this.#render(content, base),
      );
      if (!this.#isShown() || context === undefined) {
        // Asked for again where the content comes back, as a stimulus may.
        this.#presented = undefined;
        return [];
      }
      return this.#roots.flatMap(([root, document]) =>
        root == null
          ? []
          : presentCards(root, cardsOf(host.catalogCards, document), context),
      );
    } catch (error) {
      this.#hasFailed = true;
      this.#unloaded(error);
      return [];
    }
  }
}
