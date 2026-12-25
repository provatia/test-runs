import { whenShown } from "@provatia/browser-testing/shadow-roots";
import { startAttemptOf } from "@provatia/kernel-testing/management";
import { PLANETS } from "@provatia/kernel-testing/test-packages";
import {
  type Locale,
  type QtiValue,
  type RenderContext,
  ResponseChangedEvent,
  type ResponseConstraint,
  type ResponseDeclaration,
  type ResponseId,
} from "@provatia/player-components";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import {
  defaultRegistry,
  type InteractionComponent,
  interactionRenderer,
  NO_SUPPORTS,
  Registry,
} from "../../src/index.ts";
import { candidateClient, placePlayer } from "./placed-player.ts";

/** A choice interaction of a host's, a button for each choice. */
class SchoolChoice extends HTMLElement implements InteractionComponent {
  responseIdentifier!: ResponseId;
  interaction!: Element;
  context!: RenderContext;
  declaration: ResponseDeclaration | undefined;
  response: QtiValue | undefined;
  brokenConstraints: readonly ResponseConstraint[] = [];
  readOnly = false;
  supports = NO_SUPPORTS;
  locale!: Locale;

  connectedCallback(): void {
    for (const choice of this.interaction.querySelectorAll(
      "qti-simple-choice",
    )) {
      const button = document.createElement("button");
      button.textContent = choice.textContent;
      button.dataset["schoolChoice"] = choice.getAttribute("identifier") ?? "";
      button.addEventListener("click", () => {
        this.dispatchEvent(
          new ResponseChangedEvent(this.responseIdentifier, {
            base: { identifier: button.dataset["schoolChoice"] },
          }),
        );
      });
      this.append(button);
    }
  }
}

customElements.define("school-choice-interaction", SchoolChoice);

/** player/composition#Custom choice interaction */
test("choice interactions are rendered by the component a host registers, and the responses it reports are saved to the kernel", async () => {
  const { candidateSessionToken } = await startAttemptOf(PLANETS);
  const registry = new Registry(defaultRegistry);
  registry.define(
    "qti-choice-interaction",
    interactionRenderer("school-choice-interaction", () => Promise.resolve()),
  );
  const element = placePlayer(candidateSessionToken);
  element.registry = registry;
  await userEvent.click(
    await whenShown(element, '[data-school-choice="ChoiceB"]'),
  );
  expect(
    element.shadowRoot
      ?.querySelector("provatia-item")
      ?.shadowRoot?.querySelector('[part="body"]')
      ?.shadowRoot?.querySelector("provatia-choice-interaction"),
  ).toBeNull();
  const client = await candidateClient(candidateSessionToken);
  await expect
    .poll(async () => (await client.item()).responses)
    .toEqual({ RESPONSE: { base: { identifier: "ChoiceB" } } });
});
