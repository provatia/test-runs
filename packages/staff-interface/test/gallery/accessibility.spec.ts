import { testAccessibility } from "@provatia/browser-testing/gallery-tests";

import { ACCEPTED_INCOMPLETE } from "../wcag.ts";
import { GALLERY, showStory } from "./stories.ts";

testAccessibility(GALLERY, showStory, [
  ...ACCEPTED_INCOMPLETE,
  {
    rule: "bypass",
    holds:
      "A story shows one control in a page of its own, whose blocks repeat on no other page, which success criterion 2.4.1 concerns.",
  },
  {
    rule: "th-has-data-cells",
    holds:
      "A table with no row shows its column headers, and in a row of its own the text that it has none, so its headers name no data cell; success criterion 1.3.1 concerns the relations of the cells a table has.",
  },
]);
