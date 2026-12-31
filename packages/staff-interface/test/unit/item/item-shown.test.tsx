import { startTransition, useState } from "react";
import { expect, test } from "vitest";
import { page } from "vitest/browser";

import { ItemShown } from "../../../src/item/item-shown.tsx";
import { ENGLISH } from "../../../src/locales/english.ts";
import { buttonOf, press, showScreen } from "../../support.tsx";

/** An essay with a rubric for `view`, and its answer. */
function essay(view: string) {
  return {
    kernel_url: "https://kernel.example/",
    markup: `<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="sky" title="Sky" time-dependent="false" xml:lang="id">
      <qti-response-declaration identifier="ESSAY" cardinality="single" base-type="string"/>
      <qti-item-body>
        <qti-extended-text-interaction response-identifier="ESSAY"/>
        <qti-rubric-block use="scoring" view="${view}"><qti-content-body><p>Give 3 for scattering.</p></qti-content-body></qti-rubric-block>
      </qti-item-body>
    </qti-assessment-item>`,
    stimuli: [],
    responses: { ESSAY: { base: { string: "The air scatters it." } } },
  };
}

/**
 * platform/staff-interface/results#Rubric beside an answer
 * platform/staff-interface/accessibility#Rubric in another language than the interface
 */
test("what a marker alone reads of an item is named, in the language of the interface, so that it is not taken for the answer", async () => {
  const { show } = showScreen(<ItemShown answered={essay("scorer")} />);
  const guide = page.getByRole("region", { name: ENGLISH.guideForMarkers });
  const rubric = page.getByText("Give 3 for scattering.");
  await expect.element(guide).toBeVisible();
  await expect.element(rubric).toBeVisible();
  const name = guide.getByText(ENGLISH.guideForMarkers).element();
  expect(name.matches(":lang(en)")).toBe(true);
  expect(rubric.element().matches(":lang(id)")).toBe(true);

  show(<ItemShown answered={essay("candidate scorer")} />);
  await expect.poll(() => guide.query()).toBeNull();
  await expect.element(rubric).toBeVisible();
});

/** A row that shows an item once React has time to draw it. */
function Later() {
  const [isOpen, setIsOpen] = useState(false);
  return (
    <>
      <button onClick={() => startTransition(() => setIsOpen(true))}>
        Open
      </button>
      {isOpen ? <ItemShown answered={essay("scorer")} /> : null}
    </>
  );
}

test("an item comes into the page together with the row that shows it", async () => {
  const { host } = showScreen(<Later />);
  const items = await new Promise((resolve) => {
    new MutationObserver(() => {
      resolve(host.querySelectorAll("provatia-item").length);
    }).observe(host, { childList: true, subtree: true });
    press(buttonOf(host, "Open"));
  });
  expect(items).toBe(1);
});
