import { expect, type Page, type Response, test } from "@playwright/test";
import { expectFrameKept } from "@provatia/browser-testing/another-origin";
import { FRAME_SCRIPT_HASHES } from "@provatia/player-components/frame-script-hashes";

import {
  begin,
  newLearner,
  PORTABLE_RESOURCE_LINK,
} from "./learning-platform.ts";
import { playerClient } from "./player-page.ts";

/** The directives of the content security policy `policy`, by name. */
function directives(policy: string): Map<string, string[]> {
  return new Map(
    policy
      .split(";")
      .map((directive) => directive.trim().split(/\s+/u))
      .filter(([name]) => name !== undefined && name !== "")
      .map(([name = "", ...sources]) => [name, sources]),
  );
}

/** Launches in `page` the test of a portable custom interaction. */
async function launchPortable(page: Page): Promise<void> {
  await begin(page, "/launch", {
    user: newLearner(),
    link: PORTABLE_RESOURCE_LINK,
    role: "Learner",
  });
}

/** player/portable-custom-interactions#Frame sent to another site */
test("a portable custom interaction that sends its frame to another site from the LTI tool's player page reaches nothing there", async ({
  page,
}) => {
  await expectFrameKept(page, () => launchPortable(page), "Number of moons");
});

/**
 * player/portable-custom-interactions#Interaction in the LTI tool's player page
 */
test("a portable custom interaction runs in the LTI tool's player page, whose policy allows the frame's scripts by their hashes, and the kernel records its response and state", async ({
  page,
}) => {
  const documents: Response[] = [];
  page.on("response", (response) => {
    if (response.request().isNavigationRequest()) {
      documents.push(response);
    }
  });
  await launchPortable(page);
  await page
    .frameLocator("provatia-portable-custom-interaction iframe")
    .getByLabel("Number of moons")
    .fill("2");

  const playerPage = documents.findLast(
    (response) => response.url() === page.url(),
  );
  const policy = await playerPage?.headerValue("content-security-policy");
  const allowed = directives(policy ?? "");
  expect(allowed.get("script-src")).toEqual([
    "'self'",
    ...FRAME_SCRIPT_HASHES,
    expect.stringMatching(/\/v1\/assets\/$/u),
  ]);
  // What a candidate has just recorded is played from a blob.
  expect(allowed.get("media-src")).toContain("blob:");

  const client = await playerClient(page);
  await expect
    .poll(async () => {
      const item = await client.item();
      return [
        item.responses["RESPONSE" as keyof typeof item.responses],
        item.portable_custom_interactions[0]?.state,
      ];
    })
    .toEqual([{ base: { integer: 2 } }, "2"]);
});
