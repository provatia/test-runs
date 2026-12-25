import type { Snapshot } from "@provatia/attempt-controller";
import {
  type ActiveSupports,
  type Locale,
  type ToggledSupport,
  ToggleSupportEvent,
} from "@provatia/player-components";
import {
  supportedVariant,
  surroundingColors,
  toggledSupports,
  VariantOverride,
} from "@provatia/player-components/supports";
import { html, type LitElement, type ReactiveController } from "lit";

import type { KeptWithAttempt } from "./kept.js";

/**
 * The supports that change the player around the question too, and so act
 * where none is shown, as on the page before the end.
 */
const AROUND_THE_QUESTION: ReadonlySet<ToggledSupport> = new Set([
  "text-appearance",
  "high-contrast",
  "invert-display-polarity",
] as const);

/**
 * What a candidate makes of the supports of their attempt: which of them are
 * on, as the device keeps it with the attempt, and the variant of the theme and
 * the colours that those ask of the player around the item.
 */
export class CandidateSupports implements ReactiveController {
  readonly #player: LitElement;
  /** The supports the candidate turns on and off, each with a toggle. */
  readonly #toggled: readonly ToggledSupport[];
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
    this.#toggled = toggledSupports(supports, given.document);
    this.#variant = new VariantOverride(player);
    this.#root = player.renderRoot as ShadowRoot;
    // The list of the root itself would take in what is adopted later.
    this.#ownSheets = [...this.#root.adoptedStyleSheets];
    this.#active = given;
    this.#turn(kept.read("supports"));
    player.addController(this);
    player.addEventListener(
      ToggleSupportEvent.type,
      (event) => {
        const on = this.#toggled.filter((support) =>
          support === event.support
            ? event.isOn
            : this.#active.names.has(support),
        );
        kept.write("supports", on);
        this.#turn(on);
        player.requestUpdate();
      },
      { signal: this.#closing.signal },
    );
  }

  /** The supports turned on, with their parameters. */
  get active(): ActiveSupports {
    return this.#active;
  }

  /**
   * The toggles of the supports, in the words of `locale`: of those that
   * change the player around the question alone where `isQuestionShown` is
   * false.
   */
  toggles(locale: Locale, isQuestionShown: boolean) {
    return this.#toggled
      .filter((support) => isQuestionShown || AROUND_THE_QUESTION.has(support))
      .map(
        (support) =>
          html`<provatia-support-toggle
            .support=${support}
            .isOn=${this.#active.names.has(support)}
            .locale=${locale}
          ></provatia-support-toggle>`,
      );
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

  /** Has `on` alone of the candidate's supports turned on, if it is given. */
  #turn(on: readonly string[] | undefined): void {
    if (on === undefined) {
      return;
    }
    const names = new Set(this.#active.names);
    for (const support of this.#toggled) {
      names[on.includes(support) ? "add" : "delete"](support);
    }
    this.#active = { ...this.#active, names };
  }
}
