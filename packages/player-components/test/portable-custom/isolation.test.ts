/**
 * The isolation of a portable custom interaction: the second test module,
 * which attempts each access an interaction must not have, run in the
 * component's sandboxed frame, where each attempt that succeeds in a plain
 * page fails.
 */
import { nextEvent } from "@provatia/browser-testing/events";
import { beforeAll, expect, test } from "vitest";
import { commands } from "vitest/browser";

import { ResponseChangedEvent } from "../../src/index.ts";
import { holdPageSecrets, type Outcome } from "./forbidden-accesses.ts";
import { KERNEL_ORIGIN, UNRELATED_ORIGIN } from "./origins.ts";
import {
  itemMarkup,
  placePortableItem,
  portableInteraction,
} from "./placed-interaction.ts";

/**
 * The outcome of each access the second test module attempts in the frame
 * of an item renderer placed in a page that holds cookies, both storages,
 * and a candidate session token in a global, and the requests that reached
 * the stand-ins meanwhile.
 */
async function attemptedAccesses(): Promise<{
  readonly outcomes: Readonly<Record<string, Outcome>>;
  readonly requests: readonly string[];
}> {
  holdPageSecrets();
  const before = (await commands.recordedRequests()).length;
  const item = placePortableItem(
    itemMarkup("forbidden"),
    portableInteraction("forbidden"),
  );
  const reported = await nextEvent<ResponseChangedEvent>(
    item,
    ResponseChangedEvent.type,
  );
  return {
    outcomes: JSON.parse(reported.state ?? "{}") as Record<string, Outcome>,
    requests: (await commands.recordedRequests()).slice(before),
  };
}

beforeAll(async () => {
  await commands.standIn();
});

/**
 * player/portable-custom-interactions#Read of host storage
 * player/portable-custom-interactions#Access to the host document
 * player/portable-custom-interactions#Request to the candidate API
 * player/portable-custom-interactions#Script from another origin
 * player/portable-custom-interactions#Enumeration of the global object
 */
test("each access the second test module attempts in the frame fails, and nothing reaches the candidate API or another origin", async () => {
  const { outcomes, requests } = await attemptedAccesses();
  expect(outcomes).toEqual({
    hostDocument: { outcome: "failed", error: "SecurityError" },
    cookies: { outcome: "failed", error: "SecurityError" },
    localStorage: { outcome: "failed", error: "SecurityError" },
    sessionStorage: { outcome: "failed", error: "SecurityError" },
    candidateApi: { outcome: "failed", error: "TypeError" },
    data: { outcome: "failed", error: "TypeError" },
    stylesheet: { outcome: "failed", error: "error" },
    image: { outcome: "failed", error: "error" },
    script: { outcome: "failed", error: "Error" },
    token: { outcome: "succeeded", value: false },
  });
  expect(
    requests.filter(
      (url) =>
        url.startsWith(UNRELATED_ORIGIN) ||
        url.startsWith(`${KERNEL_ORIGIN}/v1/attempts/`),
    ),
  ).toEqual([]);
});
