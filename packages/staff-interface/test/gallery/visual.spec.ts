import { testScreenshots } from "@provatia/browser-testing/gallery-tests";

import { GALLERY, showStory } from "./stories.ts";

/**
 * platform/staff-interface/accessibility#Variant changed
 * platform/staff-interface/questions#Black drawing in a dark editor
 */
testScreenshots(GALLERY, showStory, [
  "controls-dialog--default",
  "controls-dialog--right-to-left",
  "controls-modal--default",
  "controls-modal--right-to-left",
  "controls-places-on-a-picture--default",
  "controls-places-on-a-picture--focused",
  "controls-popover--open",
  "controls-popover--right-to-left",
  "controls-text-editor--picture",
]);
