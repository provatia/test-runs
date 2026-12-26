/** The supports a test turns on. */
import { pnpDocument } from "@provatia/kernel-testing/pnp-document";

import { readPnpDocument } from "../src/accessibility/pnp-document.ts";
import type { ActiveSupports } from "../src/index.ts";

/**
 * The supports `names` turned on, with the parameters of the PNP document
 * holding `pnp`, or none.
 */
export function turnedOn(
  names: readonly string[],
  pnp?: string,
): ActiveSupports {
  return {
    names: new Set(names),
    document: readPnpDocument(pnp === undefined ? undefined : pnpDocument(pnp)),
  };
}
