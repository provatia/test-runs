import { once } from "node:events";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";

import { expect, onTestFinished, test } from "vitest";

import { KernelRequestError, sendToKernel } from "../src/requests.ts";

/**
 * The address of a stand-in kernel that answers its first `busy` requests
 * with 503 and `Retry-After: 1`, and the others with `{}`, and the time each
 * request reached it.
 */
async function standIn(
  busy: number,
): Promise<{ baseUrl: string; received: number[] }> {
  const received: number[] = [];
  const server = createServer((_request, response) => {
    received.push(Date.now());
    if (received.length <= busy) {
      response.writeHead(503, {
        "Content-Type": "application/problem+json",
        "Retry-After": "1",
      });
      response.end('{"status":503,"code":"temporarily_unavailable"}');
    } else {
      response.writeHead(200, { "Content-Type": "application/json" });
      response.end("{}");
    }
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  onTestFinished(() => {
    server.close();
  });
  const { port } = server.address() as AddressInfo;
  return { baseUrl: `http://127.0.0.1:${String(port)}`, received };
}

test("a request the kernel cannot take for now is sent again once after its Retry-After", async () => {
  const { baseUrl, received } = await standIn(1);
  await expect(
    sendToKernel(baseUrl, "credential", "POST", "/v1/packages", {}),
  ).resolves.toEqual({});
  expect(received).toHaveLength(2);
  expect((received[1] ?? 0) - (received[0] ?? 0)).toBeGreaterThanOrEqual(1000);
});

test("a request the kernel cannot take twice is refused with its 503", async () => {
  const { baseUrl, received } = await standIn(2);
  const sent = sendToKernel(baseUrl, "credential", "GET", "/v1/content");
  await expect(sent).rejects.toBeInstanceOf(KernelRequestError);
  await expect(sent).rejects.toMatchObject({ status: 503 });
  expect(received).toHaveLength(2);
});
