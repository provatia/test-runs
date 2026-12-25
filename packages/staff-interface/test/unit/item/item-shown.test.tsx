import { expect, test } from "vitest";

import { ItemShown } from "../../../src/item/item-shown.tsx";
import { ENGLISH } from "../../../src/locales/english.ts";
import { showScreen } from "../../support.tsx";

/** An essay with a rubric for `view`, and its answer. */
function essay(view: string) {
  return {
    kernel_url: "https://kernel.example/",
    markup: `<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="sky" title="Sky" time-dependent="false">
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

/** platform/staff-interface/results#Rubric beside an answer */
test("what a marker alone reads of an item is named, so that it is not taken for the answer", async () => {
  const { host, show } = showScreen(<ItemShown answered={essay("scorer")} />);
  const inItem = (selector: string) =>
    host
      .querySelector("provatia-item")
      ?.shadowRoot?.querySelector('[part="body"]')
      ?.shadowRoot?.querySelector(selector);
  await expect
    .poll(() => inItem("section")?.textContent.trim())
    .toBe("Give 3 for scattering.");
  expect(inItem("section")?.shadowRoot?.textContent).toBe(ENGLISH.markingGuide);
  expect(inItem("section")?.ariaLabel).toBe(ENGLISH.markingGuide);

  show(<ItemShown answered={essay("candidate scorer")} />);
  await expect
    .poll(() => inItem("p")?.textContent)
    .toBe("Give 3 for scattering.");
  expect(inItem("section")).toBeNull();
});
