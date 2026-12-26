/** Serving the files a test's page loads, as a production server does. */
import { readFile } from "node:fs/promises";
import { createServer, type Server } from "node:http";
import { extname } from "node:path";
import { gzipSync } from "node:zlib";

/** The media type of each extension served. */
const CONTENT_TYPES: Readonly<Record<string, string>> = {
  ".css": "text/css",
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".json": "application/json",
  ".svg": "image/svg+xml",
  ".woff2": "font/woff2",
};

/** A file whose name changes with its content, which a browser keeps. */
const KEPT = /\/assets\/[^/]+$/;

/** How {@link serveFiles} answers. */
interface ServeOptions {
  /**
   * Whether files are sent compressed with gzip at its highest level, so
   * that a throttled network applies to what a candidate's browser
   * receives.
   */
  readonly compress: boolean;
}

/**
 * Serves on `port` of the loopback interface the file `file` names for each
 * request path, and answers 404 when it names none or the file cannot be
 * read.
 */
export function serveFiles(
  port: number,
  file: (path: string) => URL | undefined,
  { compress }: ServeOptions,
): Server {
  return createServer((request, response) => {
    // The URL parser removes dot segments, so the path stays below "/".
    const found = file(
      new URL(request.url ?? "/", "http://localhost").pathname,
    );
    if (found === undefined) {
      response.writeHead(404).end();
      return;
    }
    readFile(found).then(
      (content) => {
        response.writeHead(200, {
          "Content-Type":
            CONTENT_TYPES[extname(found.pathname)] ??
            "application/octet-stream",
          ...(KEPT.test(found.pathname)
            ? { "Cache-Control": "public, max-age=31536000, immutable" }
            : {}),
          ...(compress ? { "Content-Encoding": "gzip" } : {}),
        });
        response.end(compress ? gzipSync(content, { level: 9 }) : content);
      },
      () => {
        response.writeHead(404).end();
      },
    );
  }).listen(port, "127.0.0.1");
}
