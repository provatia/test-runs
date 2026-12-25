/**
 * The supports that more than one entry of the gallery turns on: apart from
 * `support.ts`, which the Storybook configuration imports in Node.js, where
 * the components this imports cannot load.
 */
import { type ActiveSupports, readPnpDocument } from "../src/index.ts";

/** The supports of a candidate who has content read aloud. */
export const READS_ALOUD: ActiveSupports = {
  names: new Set(["spoken"]),
  document: readPnpDocument(
    '<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0"><spoken><reading-type>computer-read-aloud</reading-type><link-indication>none</link-indication><typing-echo>none</typing-echo></spoken></access-for-all-pnp>',
  ),
};
