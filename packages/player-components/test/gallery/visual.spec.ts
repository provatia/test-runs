import { testScreenshots } from "@provatia/browser-testing/gallery-tests";
import { VARIANTS } from "@provatia/tokens";

import { GALLERY, showStory } from "./stories.ts";

/**
 * The stories that show where things are placed, which no variant of the
 * theme changes: its tokens give colours alone.
 */
const LAYOUT = /--(?:right-to-left|shared-[\w-]+)$/;

testScreenshots(GALLERY, showStory, (id) =>
  LAYOUT.test(id) ? ["light"] : VARIANTS,
);
