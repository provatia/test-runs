/**
 * The module that a spoken question of the item bank and of the reference
 * simulations brings for a player that does not run its own, placed in the
 * page as such a player places it: a classic script that hands `define` what
 * it registers.
 */
import { expect, onTestFinished, vi } from "vitest";

import MODULE from "../../../crates/provatia-authoring/src/questions/recording.js?raw";

/** The value of a response of base type `file`. */
export interface FileResponse {
  readonly base: {
    readonly file: {
      readonly data: string;
      readonly mime: string;
      readonly name?: string;
    };
  };
}

/** The interaction, as the module gives it to the player. */
interface Interaction {
  readonly typeIdentifier: string;
  getResponse(): FileResponse | undefined;
  getState(): string;
  oncompleted(): void;
}

/** What the module registers. */
interface Registered {
  readonly typeIdentifier: string;
  getInstance(
    dom: HTMLElement,
    configuration: Record<string, unknown>,
    state?: string,
  ): Interaction;
}

/** The module, loaded by a page as RequireJS loads it. */
function loadModule(): Registered {
  const registered: Registered[] = [];
  vi.stubGlobal(
    "define",
    (names: string[], load: (context: unknown) => void) => {
      expect(names).toEqual(["qtiCustomInteractionContext"]);
      load({ register: (module: Registered) => registered.push(module) });
    },
  );
  const script = document.createElement("script");
  script.textContent = MODULE;
  document.head.append(script);
  script.remove();
  const [module] = registered;
  if (module === undefined) {
    throw new Error("the module registered nothing");
  }
  return module;
}

/**
 * The interaction placed in the page, preparing and recording for a second
 * each, with the events that reach what holds it, in order.
 */
export function placeModule(
  configuration: Record<string, unknown> = {},
  state?: string,
) {
  const page = document.createElement("div");
  const dom = document.createElement("div");
  page.append(dom);
  document.body.append(page);
  const reported: CustomEvent<unknown>[] = [];
  page.addEventListener("qti-interaction-changed", (event) => {
    reported.push(event as CustomEvent<unknown>);
  });
  const onready = vi.fn();
  const module = loadModule();
  const interaction = module.getInstance(
    dom,
    {
      properties: { preparationSeconds: "1", responseSeconds: "1" },
      responseIdentifier: "RESPONSE",
      onready,
      ...configuration,
    },
    state,
  );
  expect(onready).toHaveBeenCalledWith(interaction, interaction.getState());
  onTestFinished(() => {
    interaction.oncompleted();
    page.remove();
  });
  return { dom, interaction, module, reported };
}

/** What the live region of `dom` says, in English. */
export function said(dom: HTMLElement): string | undefined {
  return dom.querySelector('[role="status"] [lang="en"]')?.textContent;
}

/** The button of `dom` that starts, where it is shown. */
export function startOf(dom: HTMLElement): HTMLButtonElement | undefined {
  const button = dom.querySelector("button");
  return button === null || button.hidden ? undefined : button;
}
