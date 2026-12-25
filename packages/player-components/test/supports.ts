/** The supports a test turns on, and the PNP documents they come from. */
import { type ActiveSupports, readPnpDocument } from "../src/index.ts";

/** A PNP document holding `content`, its elements of supports. */
export function pnpDocument(content: string): string {
  return `<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0">${content}</access-for-all-pnp>`;
}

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
