import { asError } from "@provatia/attempt-controller";
import type { CatalogCard } from "@provatia/kernel-client";

import { RenderingFailedEvent } from "../events.js";
import type { Locale } from "../locales/locale.js";
import type { Registry } from "../content/registry.js";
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
  /** The support each card names, once asked for. */
  #supports: readonly (string | null)[] | undefined;
  #presented: Promise<readonly CardPresentation[]> | undefined;
  #shown: Promise<void> = Promise.resolve();

  /**
   * The cards of `host` in `roots`, presented once `ready` settles, unless
   * it settles false or `isShown` says that the content has been replaced by
   * then.
   */
  constructor(
    host: CardHost,
    roots: readonly CardRoot[],
    isShown: () => boolean,
    ready: () => Promise<boolean> = () => Promise.resolve(true),
  ) {
    this.#host = host;
    this.#roots = roots;
    this.#isShown = isShown;
    this.#ready = ready;
  }

  /** Settles once the cards last asked for show. */
  get shown(): Promise<void> {
    return this.#shown;
  }

  /**
   * Shows each card while `supports` turns its support on, and hides the
   * others. Cards that cannot be shown are reported with a
   * `RenderingFailedEvent`.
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
   * Whether `supports` turns on the support of a card of the documents, or
   * any where a card names none, whose fault presenting it reports.
   */
  #areUsed({ names }: ActiveSupports): boolean {
    if (names.size === 0) {
      return false;
    }
    this.#supports ??= this.#roots
      .flatMap(([, document]) => this.#cardsOf(document))
      .map(({ card }) =>
        new DOMParser()
          .parseFromString(card, "application/xml")
          .documentElement.getAttribute("support"),
      );
    return this.#supports.some(
      (support) => support === null || names.has(support),
    );
  }

  /** The cards of `document`. */
  #cardsOf(document: CardDocument): CatalogCard[] {
    return this.#host.catalogCards.filter((card) =>
      isSameDocument(card.document, document),
    );
  }

  /** Presents the cards at the elements that refer to their catalogs. */
  async #present(): Promise<readonly CardPresentation[]> {
    const host = this.#host;
    if (!(await this.#ready())) {
      return [];
    }
    try {
      const { cardContext, presentCards } = await import("./catalog-cards.js");
      const context = await cardContext(host);
      if (!this.#isShown() || context === undefined) {
        return [];
      }
      return this.#roots.flatMap(([root, document]) =>
        root == null
          ? []
          : presentCards(root, this.#cardsOf(document), context),
      );
    } catch (error) {
      host.dispatchEvent(new RenderingFailedEvent(asError(error)));
      return [];
    }
  }
}
