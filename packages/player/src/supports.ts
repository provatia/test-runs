import type { Snapshot } from "@provatia/attempt-controller";
import {
  type ActiveSupports,
  type AppliedSupport,
  initialSupports,
  NO_SUPPORTS,
  supportedColors,
  supportedVariant,
  toggledSupports,
  ToggleSupportEvent,
  VariantOverride,
} from "@provatia/player-components";
import type { LitElement, ReactiveController } from "lit";

/**
 * The supports that change the player around the question too, and so act
 * where none is shown, as on the page before the end.
 */
export const PLAYER_SUPPORTS: ReadonlySet<AppliedSupport> = new Set([
  "text-appearance",
  "high-contrast",
  "invert-display-polarity",
] as const);

/**
 * The supports of the candidate whose attempt a player shows: those turned on,
 * those the candidate turns on and off, and the variant of the theme and the
 * colours they ask of the player around the item.
 */
export class CandidateSupports implements ReactiveController {
  readonly #player: LitElement;
  /** The variant of the theme the supports name on the player. */
  readonly #variant: VariantOverride;
  #active: ActiveSupports = NO_SUPPORTS;
  #toggled: readonly AppliedSupport[] = [];
  /** The supports whose colours the player has, or is to have. */
  #colored: ActiveSupports = NO_SUPPORTS;
  /** The stylesheets of the player itself. */
  #ownSheets: readonly CSSStyleSheet[] | undefined;

  constructor(player: LitElement) {
    this.#player = player;
    this.#variant = new VariantOverride(player);
    player.addController(this);
    player.addEventListener(ToggleSupportEvent.type, (event) => {
      this.#toggle(event);
    });
  }

  /** The supports turned on, with their parameters. */
  get active(): ActiveSupports {
    return this.#active;
  }

  /** The supports the candidate turns on and off, each with a toggle. */
  get toggled(): readonly AppliedSupport[] {
    return this.#toggled;
  }

  /** Takes up the supports of the attempt `snapshot` shows. */
  open({ supports, pnpDocument }: Snapshot): void {
    this.#active = initialSupports(supports, pnpDocument);
    this.#toggled = toggledSupports(supports, this.#active.document);
  }

  /** Turns every support off, as the attempt is closed. */
  close(): void {
    this.#active = NO_SUPPORTS;
    this.#toggled = [];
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
      // A module that does not load is reported by the item renderer, which
      // asks for the same one, and asked for again at the next update.
      this.#color(this.#active).catch(() => {
        this.#colored = NO_SUPPORTS;
      });
    }
  }

  #toggle({ support, isOn }: ToggleSupportEvent): void {
    if (!this.#toggled.includes(support)) {
      return;
    }
    const names = new Set(this.#active.names);
    if (isOn) {
      names.add(support);
    } else {
      names.delete(support);
    }
    this.#active = { ...this.#active, names };
    this.#player.requestUpdate();
  }

  /** Takes the colours `supports` ask for, unless others are asked for since. */
  async #color(supports: ActiveSupports): Promise<void> {
    const colors = await supportedColors(supports);
    if (this.#colored === supports) {
      const root = this.#player.renderRoot as ShadowRoot;
      // The list of the root itself would take in what is adopted later.
      this.#ownSheets ??= [...root.adoptedStyleSheets];
      root.adoptedStyleSheets = [
        ...this.#ownSheets,
        ...(colors === undefined ? [] : [colors]),
      ];
    }
  }
}
