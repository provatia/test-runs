import type { Snapshot } from "@provatia/attempt-controller";
import {
  type ActiveSupports,
  type Locale,
  type ToggledSupport,
  ToggleSupportEvent,
} from "@provatia/player-components";
import {
  ChooseDisplayEvent,
  type DisplayChoice,
  DisplayOffer,
  elementNameOf,
  loadDisplayPanel,
  supportedVariant,
  surroundingColors,
  toggledSupports,
  VariantOverride,
} from "@provatia/player-components/supports";
import { html, type LitElement, type ReactiveController } from "lit";

import type { KeptWithAttempt } from "./kept.js";

/**
 * What a candidate makes of the supports of their attempt: which of them are
 * on, and what they chose in "Display", as the device keeps both with the
 * attempt, and the variant of the theme and the colours that those ask of the
 * player around the item.
 */
export class CandidateSupports implements ReactiveController {
  readonly #player: LitElement;
  /** The supports that the candidate's document turns on. */
  readonly #given: ActiveSupports;
  /** The supports the candidate turns on and off, each with a toggle. */
  readonly #toggled: readonly ToggledSupport[];
  /** Those of them that are on. */
  #on: readonly ToggledSupport[];
  /** What the candidate may choose in "Display". */
  readonly #offer: DisplayOffer;
  /** What they chose in it, once they have. */
  #choice: DisplayChoice | undefined;
  /** The variant of the theme the supports name on the player. */
  readonly #variant: VariantOverride;
  readonly #root: ShadowRoot;
  /** The stylesheets of the player itself. */
  readonly #ownSheets: readonly CSSStyleSheet[];
  readonly #closing = new AbortController();
  #active: ActiveSupports;
  /** The supports whose colours the player has. */
  #colored: ActiveSupports | undefined;

  /**
   * The supports of an attempt that `player` shows: `given`, those of `supports`
   * that its document turns on, but for what the candidate changed, as `kept`
   * holds it.
   */
  constructor(
    player: LitElement,
    supports: Snapshot["supports"],
    given: ActiveSupports,
    kept: KeptWithAttempt,
  ) {
    this.#player = player;
    this.#given = given;
    this.#toggled = toggledSupports(supports, given.document);
    this.#offer = new DisplayOffer(supports, given.document);
    const on = kept.read("supports");
    this.#on = this.#toggled.filter(
      (support) =>
        on?.includes(support) ?? given.names.has(elementNameOf(support)),
    );
    this.#choice = this.#choiceOf(kept.read("display"));
    this.#variant = new VariantOverride(player);
    this.#root = player.renderRoot as ShadowRoot;
    // The list of the root itself would take in what is adopted later.
    this.#ownSheets = [...this.#root.adoptedStyleSheets];
    this.#active = this.#made();
    player.addController(this);
    const { signal } = this.#closing;
    player.addEventListener(
      ToggleSupportEvent.type,
      (event) => {
        this.#on = this.#toggled.filter((support) =>
          support === event.support ? event.isOn : this.#on.includes(support),
        );
        kept.write("supports", this.#on);
        this.#active = this.#made();
        player.requestUpdate();
      },
      { signal },
    );
    player.addEventListener(
      ChooseDisplayEvent.type,
      ({ choice }) => {
        this.#choice = choice;
        kept.write("display", [
          String(choice.size),
          choice.colors,
          String(choice.isOwnLettering),
        ]);
        this.#active = this.#made();
        player.requestUpdate();
      },
      { signal },
    );
  }

  /** The supports turned on, with their parameters. */
  get active(): ActiveSupports {
    return this.#active;
  }

  /**
   * The controls of the supports, in the words of `locale`: "Display", and a
   * toggle for each of the others. Where `isQuestionShown` is false, "Display"
   * alone, with the colours, which change the player around the question too.
   */
  controls(locale: Locale, isQuestionShown: boolean) {
    const { sizes, colors } = this.#offer;
    const display =
      colors.length > 0 || (isQuestionShown && sizes.length > 0)
        ? [
            html`<provatia-display
              .offer=${this.#offer}
              .choice=${this.#choice}
              .isQuestionShown=${isQuestionShown}
              .locale=${locale}
            ></provatia-display>`,
          ]
        : [];
    const toggles = (isQuestionShown ? this.#toggled : []).map(
      (support) =>
        html`<provatia-support-toggle
          .support=${support}
          .isOn=${this.#on.includes(support)}
          .locale=${locale}
        ></provatia-support-toggle>`,
    );
    return [...display, ...toggles];
  }

  /**
   * Loads what the controls open with, which no first question needs, so that
   * it is there without a connection.
   */
  async loadLater(): Promise<void> {
    if (this.#offer.sizes.length + this.#offer.colors.length > 0) {
      await loadDisplayPanel();
    }
  }

  /** Leaves the player as it was, as the attempt is closed. */
  close(): void {
    this.#closing.abort();
    this.#player.removeController(this);
    this.#variant.apply(undefined);
    this.#root.adoptedStyleSheets = [...this.#ownSheets];
  }

  /**
   * Names on the player the variant of the theme the supports ask for, high
   * contrast or the inverted polarity of the dark variant, which every
   * component inside takes, and gives it their colours.
   */
  hostUpdated(): void {
    this.#variant.apply(supportedVariant(this.#active));
    if (this.#colored !== this.#active) {
      this.#colored = this.#active;
      this.#root.adoptedStyleSheets = [
        ...this.#ownSheets,
        surroundingColors(this.#active),
      ];
    }
  }

  /** The supports of the document, with what the candidate made of them. */
  #made(): ActiveSupports {
    const names = new Set(this.#given.names);
    for (const support of this.#toggled) {
      names[this.#on.includes(support) ? "add" : "delete"](
        elementNameOf(support),
      );
    }
    return this.#choice === undefined
      ? { ...this.#given, names }
      : this.#offer.apply(names, this.#choice);
  }

  /** What `kept` says that the candidate chose, as far as it is offered. */
  #choiceOf(kept: readonly string[] | undefined): DisplayChoice | undefined {
    if (kept === undefined) {
      return undefined;
    }
    const [size, colors, isOwnLettering] = kept;
    const offer = this.#offer;
    return {
      size:
        offer.sizes.find((offered) => String(offered) === size) ??
        offer.given.size,
      colors:
        offer.colors.find((offered) => offered === colors) ??
        offer.given.colors,
      isOwnLettering: offer.hasLettering && isOwnLettering === "true",
    };
  }
}
