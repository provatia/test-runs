/**
 * Serves the gallery Storybook built in a directory, for the tests of the
 * gallery. It runs in the Playwright image with nothing but Node.js.
 *
 * Usage: `node serve-gallery.ts <directory> <port>`
 */
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

import { serveFiles } from "./static-server.ts";

const [, , directory = "", port] = process.argv;

/** The built gallery. */
const GALLERY = pathToFileURL(`${resolve(directory)}/`);

serveFiles(
  Number(port),
  (path) =>
    new URL(`.${path.endsWith("/") ? `${path}index.html` : path}`, GALLERY),
  { compress: false },
);
