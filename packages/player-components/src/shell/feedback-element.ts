import { asError } from "@provatia/attempt-controller";
import type { CatalogCard } from "@provatia/kernel-client";
import type { PropertyDeclarations, PropertyValues } from "lit";

import {
  type ActiveSupports,
  holdsRecordings,
  NO_SUPPORTS,
} from "../accessibility/active-supports.js";
import { AppliedPresentation } from "../accessibility/applied-presentation.js";
import { DocumentCards } from "../accessibility/card-documents.js";
import { ReadAloudControl } from "../accessibility/read-aloud-control.js";
import {
  type contentChange,
  isContentChanged,
  renewAssets,
} from "../content/content-changes.js";
import { type ContentSetting, loadPartAgain } from "../content/content-part.js";
import type { Registry } from "../content/registry.js";
import { RenderingFailedEvent } from "../events.js";
import { defaultRegistry } from "../item/default-registry.js";
import type { ItemPart } from "../item/item-rendering.js";
import { LaterElement } from "./later-element.js";

/**
 * A component that shows feedback of the kernel, each in a shadow root of its
 * own, with its catalog cards and in the presentation that the supports of the
 * candidate ask for.
 */
export abstract class FeedbackElement extends LaterElement {
  static override properties: PropertyDeclarations = {
    catalogCards: { attribute: false, hasChanged: isContentChanged },
    supports: { attribute: false },
    suspended: { attribute: false },
    base: { attribute: false },
    registry: { attribute: false },
  };

  /**
   * The catalog cards of the item view, as it gives them, of which those of
   * the feedback are presented; none unless the host gives them.
   */
  declare catalogCards: readonly CatalogCard[];

  /**
   * The supports turned on for the candidate, with the parameters the PNP
   * document gives them; none unless the host gives them.
   */
  declare supports: ActiveSupports;

  /**
   * Whether the attempt stands still, as while a client has it suspended,
   * false unless the host gives another: what sounds in the feedback stops, no
   * control plays it, and it goes on from where it stood afterwards.
   */
  declare suspended: boolean;

  /**
   * The kernel's base URL, against which the path-absolute asset URLs of
   * the feedback resolve. Nothing is shown until it is set.
   */
  declare base: string | undefined;

  /** The renderers of the feedback's content. */
  declare registry: Registry;

  /** The feedback shown. */
  protected parts: readonly ItemPart[] = [];
  /** The language of the feedback, where its document declares one. */
  protected language: string | undefined;
  protected readonly readAloud = new ReadAloudControl(this, () => this.#roots);
  #cards: DocumentCards | undefined;
  /** The feedback whose presentation was last asked for. */
  #presented: readonly ItemPart[] | undefined;
  readonly #presentation = new AppliedPresentation(this);
  /** Settles once the presentation last asked for is applied. */
  #presenting: Promise<unknown> = Promise.resolve();

  constructor() {
    super();
    this.catalogCards = [];
    this.supports = NO_SUPPORTS;
    this.suspended = false;
    this.base = undefined;
    this.registry = defaultRegistry;
  }

  /**
   * Asks again for what of the feedback failed to load, as a host does once the
   * connection is back.
   */
  loadAgain(): void {
    this.parts.forEach(loadPartAgain);
    this.#cards?.loadAgain();
    // For the cards, and the presentation that the supports ask for.
    this.requestUpdate();
  }

  get #roots(): ShadowRoot[] {
    return this.parts.map(({ root }) => root);
  }

  /**
   * Does what `change` asks for: gives the files of the feedback the URLs of
   * `given`, what the host gave, or shows what `render` makes of it.
   */
  protected follow(
    change: ReturnType<typeof contentChange>,
    given: unknown,
    render: (setting: ContentSetting) => readonly ItemPart[],
  ): void {
    if (change === "renewed") {
      for (const root of this.#roots) {
        renewAssets(root, given);
      }
    }
    if (change !== "replaced") {
      return;
    }
    this.readAloud.stop();
    this.parts = [];
    this.#cards = undefined;
    const { base, registry, locale } = this;
    if (base === undefined) {
      return;
    }
    try {
      const parts = render({
        registry,
        base: new URL(base),
        locale,
        holdsMedia: holdsRecordings(this.supports),
        unloaded: (error) => this.#report(error),
      });
      this.parts = parts;
      this.#cards = new DocumentCards(
        this,
        parts.map(({ root, document }) => [root, document]),
        () => this.parts === parts,
      );
    } catch (error) {
      this.#report(error);
    }
  }

  protected override updated(changed: PropertyValues<this>): void {
    const { parts, supports } = this;
    if (parts.length === 0) {
      return;
    }
    if (changed.has("supports") || this.#presented !== parts) {
      this.#presented = parts;
      this.#presenting = this.#presentation
        .apply(supports, this.#roots, this.language)
        .catch((error: unknown) => {
          // The next update asks for it again.
          this.#presented = undefined;
          this.#report(error);
        });
    }
    this.#cards?.show(supports);
  }

  /**
   * Resolves once the feedback is rendered, its stylesheets have loaded or
   * failed to, its catalog cards are presented, and the presentation the
   * supports ask for is applied.
   */
  protected override async getUpdateComplete(): Promise<boolean> {
    const complete = await super.getUpdateComplete();
    await Promise.all(this.parts.map(({ styled }) => styled));
    await this.#cards?.shown;
    await this.#presenting;
    return complete;
  }

  #report(error: unknown): void {
    this.dispatchEvent(new RenderingFailedEvent(asError(error)));
  }
}
