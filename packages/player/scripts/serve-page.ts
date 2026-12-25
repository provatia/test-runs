/**
 * Serves a host page at `/` and the built player bundle at `/bundle/` as a
 * production server does, compressed with gzip, so that the reference
 * device's network applies to what a candidate's browser receives. The
 * page's path is relative to the working directory. Without a port, it
 * listens on one the system assigns; either way it prints the page's
 * address once it listens.
 *
 * Usage: `node scripts/serve-page.ts <page> [port]`
 */
import { once } from "node:events";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { listeningPort } from "@provatia/browser-testing/ports";
import { serveFiles } from "@provatia/browser-testing/static-server";

/** The directory `pnpm build` writes the bundle to, served at `/bundle/`. */
const BUNDLE = new URL("../dist/bundle/", import.meta.url);

const [page, port = "0"] = process.argv.slice(2);
if (page === undefined) {
  console.error("Usage: node scripts/serve-page.ts <page> [port]");
  process.exit(2);
}
const pageFile = pathToFileURL(resolve(page));

const server = serveFiles(
  Number(port),
  (path) => {
    if (path === "/") {
      return pageFile;
    }
    const name = /^\/bundle\/((?:assets\/)?[\w.-]+\.(?:css|js))$/.exec(
      path,
    )?.[1];
    return name === undefined ? undefined : new URL(name, BUNDLE);
  },
  { compress: true },
);
await once(server, "listening");
console.log(`http://127.0.0.1:${listeningPort(server)}/`);
