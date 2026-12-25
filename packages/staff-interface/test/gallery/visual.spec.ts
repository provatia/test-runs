import { testScreenshots } from "@provatia/browser-testing/gallery-tests";

import { GALLERY, showStory } from "./stories.ts";

/** platform/staff-interface/accessibility#Variant changed */
testScreenshots(GALLERY, showStory);
