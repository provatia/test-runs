/**
 * A proxy in front of the kernel that records every request reaching it,
 * whatever sent it: the client's `fetch`, the global one, a beacon, or a
 * WebSocket handshake, which a recorder inside the page could miss.
 */
import { createServer, type IncomingMessage } from "node:http";
import type { AddressInfo } from "node:net";
import type { Duplex } from "node:stream";

import {
  MAX_WAIT_SECONDS,
  WAIT_MARGIN_MILLISECONDS,
} from "@provatia/kernel-client";

/**
 * The path at which the proxy answers with the requests it recorded before
 * that one, rather than passing it to the kernel.
 */
export const RECORDED_PATH = "/recorded-requests";

/**
 * Timeout of a request passed to the kernel, until its complete answer:
 * longer than a longest waiting request, which the client gives up on
 * first.
 */
const FORWARD_TIMEOUT_MILLISECONDS =
  MAX_WAIT_SECONDS * 1000 + 2 * WAIT_MARGIN_MILLISECONDS;

/**
 * The headers that describe one connection, which the proxy neither passes
 * on nor returns (RFC 9110, section 7.6.1), and those the proxy sets
 * itself: the host it sends to, and the length and coding of a body that
 * `fetch` has already decoded.
 */
const UNFORWARDED_HEADERS = new Set([
  "connection",
  "keep-alive",
  "transfer-encoding",
  "upgrade",
  "host",
  "content-length",
  "content-encoding",
]);

/** A request that reached the proxy. */
export interface RecordedRequest {
  readonly method: string;
  /** The path and query of the request. */
  readonly target: string;
  readonly authorization: string | null;
  /**
   * The method a CORS preflight asks permission for, its
   * `Access-Control-Request-Method` header.
   */
  readonly preflightFor: string | null;
}

/** A running proxy. */
export interface RecordingProxy {
  /** The proxy's base URL, which a client uses as the kernel's. */
  readonly url: string;
  /** Stops the proxy, ending the requests it is passing on. */
  readonly close: () => void;
}

/** The headers of `message` that the proxy passes on. */
function forwardedHeaders(
  message: IncomingMessage | Response,
): [string, string][] {
  const entries =
    message instanceof Response
      ? [...message.headers]
      : Object.entries(message.headers).flatMap(([name, value]) =>
          value === undefined ? [] : [[name, [value].flat().join(", ")]],
        );
  return (entries as [string, string][]).filter(
    ([name]) => !UNFORWARDED_HEADERS.has(name.toLowerCase()),
  );
}

/** The body of `request`, read whole. */
async function body(
  request: IncomingMessage,
): Promise<Uint8Array<ArrayBuffer>> {
  const chunks: Buffer[] = [];
  for await (const chunk of request) {
    chunks.push(chunk as Buffer);
  }
  return new Uint8Array(Buffer.concat(chunks));
}

/** `request` as the proxy records it. */
function recordOf(request: IncomingMessage): RecordedRequest {
  return {
    method: request.method ?? "GET",
    target: request.url ?? "/",
    authorization: request.headers.authorization ?? null,
    preflightFor:
      request.headers["access-control-request-method"]?.toString() ?? null,
  };
}

/**
 * Starts a proxy on a free port of the loopback interface that passes every
 * request on to the kernel at `kernelUrl` and records it, except that a
 * `GET` of {@link RECORDED_PATH} is answered with the requests recorded
 * before it, as JSON readable from any origin. A request to upgrade the
 * connection, such as a WebSocket handshake, is recorded and refused.
 */
export async function startRecordingProxy(
  kernelUrl: string,
): Promise<RecordingProxy> {
  const recorded: RecordedRequest[] = [];
  const server = createServer((request, response) => {
    const target = request.url ?? "/";
    const before = [...recorded];
    recorded.push(recordOf(request));
    if (request.method === "GET" && target === RECORDED_PATH) {
      response
        .writeHead(200, {
          "Content-Type": "application/json",
          "Access-Control-Allow-Origin": "*",
        })
        .end(JSON.stringify(before));
      return;
    }
    const ended = new AbortController();
    response.on("close", () => {
      ended.abort();
    });
    const forward = async () => {
      const content = await body(request);
      const answer = await fetch(new URL(target, kernelUrl), {
        method: request.method ?? "GET",
        headers: forwardedHeaders(request),
        body: content.length === 0 ? null : content,
        signal: AbortSignal.any([
          ended.signal,
          AbortSignal.timeout(FORWARD_TIMEOUT_MILLISECONDS),
        ]),
      });
      const answerBody = Buffer.from(await answer.arrayBuffer());
      response
        .writeHead(answer.status, forwardedHeaders(answer))
        .end(answerBody);
    };
    forward().catch(() => {
      // A request its sender gave up on has no one to answer; any other
      // failure reaches the sender as a failed request.
      if (!ended.signal.aborted) {
        response.writeHead(502).end();
      }
    });
  });
  server.on("upgrade", (request: IncomingMessage, socket: Duplex) => {
    recorded.push(recordOf(request));
    socket.destroy();
  });
  await new Promise<void>((resolve) => {
    server.listen(0, "127.0.0.1", resolve);
  });
  const { port } = server.address() as AddressInfo;
  return {
    url: `http://127.0.0.1:${port}`,
    close: () => {
      server.closeAllConnections();
      server.close();
    },
  };
}
