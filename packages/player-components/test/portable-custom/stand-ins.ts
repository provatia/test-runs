/**
 * The parties the tests of portable custom interactions load from, stood in
 * for by routes of the page Vitest drives, which reach every frame of it:
 * the kernel, which serves the files of `content/portable/` and the
 * conformance suite's fixtures as the assets of a delivery and answers
 * the candidate API; and an unrelated origin, which serves a module, a
 * stylesheet, an image, and data to any page. Each request that reaches
 * either is recorded. The routes are commands of a Vitest project, run in
 * Node.js with the Playwright page.
 */
import { readFile } from "node:fs/promises";

import type { Page, Route } from "playwright";
import type { BrowserCommand } from "vitest/node";

import {
  ASSETS_PATH,
  FIXTURES_PATH,
  KERNEL_ORIGIN,
  UNANSWERED_PATH,
  UNRELATED_ORIGIN,
} from "./origins.ts";

/** The files the unrelated origin serves, by path. */
const UNRELATED_FILES: Readonly<
  Record<string, { readonly type: string; readonly body: string }>
> = {
  "/d3.js": {
    type: "text/javascript",
    body: 'define([], function () { return { origin: "unrelated" }; });',
  },
  "/styles.css": { type: "text/css", body: "p { color: red; }" },
  "/image.svg": {
    type: "image/svg+xml",
    body: '<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"/>',
  },
  "/data.json": { type: "application/json", body: '{"origin":"unrelated"}' },
};

/**
 * The directory of the files that each module loads, by what its URL holds
 * before its path: the package `content/portable/`, and the fixtures of the
 * conformance suite.
 */
const ROOTS: readonly (readonly [string, URL])[] = [
  [ASSETS_PATH, new URL("../../../../content/portable/", import.meta.url)],
  [
    `${FIXTURES_PATH}rendering/`,
    new URL("../../../../conformance/fixtures/rendering/", import.meta.url),
  ],
];

/** The media type of each extension of the files served. */
const CONTENT_TYPES: Readonly<Record<string, string>> = {
  ".js": "text/javascript",
  ".css": "text/css",
};

/** The URLs of the requests that reached each stand-in, in order. */
const requests: string[] = [];

/** The texts a test has the kernel's stand-in serve, by asset path. */
const texts = new Map<string, string>();

/** The pages whose routes are set. */
const routed = new WeakSet<Page>();

/**
 * The body of the asset at `path`: a text a test gave for it, or the file a
 * root of the delivery holds at it, or `undefined` for none.
 */
async function assetBody(path: string): Promise<Buffer | string | undefined> {
  const text = texts.get(path);
  if (text !== undefined) {
    return text;
  }
  const root = ROOTS.find(([prefix]) => path.startsWith(prefix));
  if (root === undefined) {
    return undefined;
  }
  const [prefix, directory] = root;
  try {
    return await readFile(new URL(path.slice(prefix.length), directory));
  } catch {
    // A file the package lacks is answered as the kernel answers it.
    return undefined;
  }
}

/**
 * Answers a request for an asset of the delivery, as the kernel's asset
 * route does: from any origin, and with the media type of the file's
 * extension; a path the delivery holds no asset at is not found. A request
 * for a path below `UNANSWERED_PATH` is never answered, as a location
 * that sends nothing.
 */
async function serveAsset(route: Route, path: string): Promise<void> {
  if (path.startsWith(UNANSWERED_PATH)) {
    return;
  }
  const body = await assetBody(path);
  if (body === undefined) {
    await route.fulfill({ status: 404 });
    return;
  }
  const extension = path.slice(path.lastIndexOf("."));
  await route.fulfill({
    status: 200,
    headers: {
      "Access-Control-Allow-Origin": "*",
      "Content-Type": CONTENT_TYPES[extension] ?? "application/octet-stream",
    },
    body,
  });
}

/** Sets the routes of the stand-ins on the page, once. */
const standIn: BrowserCommand = async ({ page }) => {
  if (routed.has(page)) {
    return;
  }
  routed.add(page);
  await page.route(`${KERNEL_ORIGIN}/**`, async (route) => {
    const url = new URL(route.request().url());
    requests.push(url.href);
    if (url.pathname.startsWith("/v1/assets/")) {
      await serveAsset(route, url.pathname);
      return;
    }
    // The candidate API answers any page, as the kernel's candidate
    // endpoints do.
    await route.fulfill({
      status: 200,
      headers: {
        "Access-Control-Allow-Origin": "*",
        "Content-Type": "application/json",
      },
      body: "{}",
    });
  });
  await page.route(`${UNRELATED_ORIGIN}/**`, async (route) => {
    const url = new URL(route.request().url());
    requests.push(url.href);
    const file = UNRELATED_FILES[url.pathname];
    await route.fulfill(
      file === undefined
        ? { status: 404 }
        : {
            status: 200,
            headers: {
              "Access-Control-Allow-Origin": "*",
              "Content-Type": file.type,
            },
            body: file.body,
          },
    );
  });
};

/** The URLs of the requests that reached the stand-ins so far, in order. */
const recordedRequests: BrowserCommand = () => [...requests];

/** Has the kernel's stand-in serve `text` as the asset at the path `path`. */
const serveText: BrowserCommand<[path: string, text: string]> = (
  _context,
  path,
  text,
) => {
  texts.set(path, text);
};

/** Has the kernel's stand-in stop serving the text given for `path`. */
const withdrawText: BrowserCommand<[path: string]> = (_context, path) => {
  texts.delete(path);
};

/** The commands of the stand-ins, for the configuration of the project. */
export const STAND_IN_COMMANDS = {
  standIn,
  recordedRequests,
  serveText,
  withdrawText,
};

declare module "vitest/browser" {
  interface BrowserCommands {
    /** Sets the routes of the stand-ins, once for the page. */
    standIn: () => Promise<void>;
    /** The URLs of the requests that reached the stand-ins so far. */
    recordedRequests: () => Promise<string[]>;
    /** Has the kernel's stand-in serve a text as the asset at a path. */
    serveText: (path: string, text: string) => Promise<void>;
    /** Has the kernel's stand-in stop serving the text given for a path. */
    withdrawText: (path: string) => Promise<void>;
  }
}
