/**
 * The supports that more than one entry of the gallery turns on: apart from
 * `support.ts`, which the Storybook configuration imports in Node.js, where
 * the components this imports cannot load.
 */
import { pnpDocument } from "@provatia/kernel-testing/pnp-document";

import { readPnpDocument } from "../src/accessibility/pnp-document.ts";
import type { ActiveSupports } from "../src/index.ts";

/** The supports of a candidate who has content read aloud. */
export const READS_ALOUD: ActiveSupports = {
  names: new Set(["spoken"]),
  document: readPnpDocument(
    pnpDocument(
      "<spoken><reading-type>computer-read-aloud</reading-type><link-indication>none</link-indication><typing-echo>none</typing-echo></spoken>",
    ),
  ),
};
