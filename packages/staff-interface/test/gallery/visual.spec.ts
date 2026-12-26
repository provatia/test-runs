import { testScreenshots } from "@provatia/browser-testing/gallery-tests";

import { GALLERY, showStory } from "./stories.ts";

/**
 * platform/staff-interface/accessibility#Variant changed
 * platform/staff-interface/questions#Black drawing in a dark editor
 */
testScreenshots(GALLERY, showStory);
