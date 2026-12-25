/**
 * The loading of the choices of "Display", in a file of its own: Vitest gives
 * each file a page, where no other test has loaded that code.
 */
import { whenShown } from "@provatia/browser-testing/shadow-roots";
import { pnpDocument } from "@provatia/kernel-testing/pnp-document";
import { PLANETS } from "@provatia/kernel-testing/test-packages";
import { expect, test } from "vitest";

import "../../src/index.ts";
import { openPlayer } from "./placed-player.ts";

/** player/accessibility#Display without a connection */
test('the choices of "Display" load once the first question is shown, before the candidate asks for them', async () => {
  const element = await openPlayer(PLANETS, {
    pnpDocument: pnpDocument(
      "<text-appearance/><activate-as-option-set><text-appearance/></activate-as-option-set>",
    ),
  });
  await whenShown(element, "[data-choice-identifier]");
  await expect
    .poll(() =>
      performance
        .getEntriesByType("resource")
        .some(({ name }) => name.includes("/shell/display-panel")),
    )
    .toBe(true);
});
