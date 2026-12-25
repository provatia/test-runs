import { expect, type Page, type Response, test } from "@playwright/test";
import { expectFrameKept } from "@provatia/browser-testing/another-origin";
import { CandidateClient } from "@provatia/kernel-client";
import { kernelUrl } from "@provatia/kernel-testing/environment";
import { FRAME_SCRIPT_HASHES } from "@provatia/player-components/frame-script-hashes";

import { learningPlatformUrl, PORTABLE_RESOURCE_LINK } from "./addresses.ts";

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
  const launch = new URL("/launch", learningPlatformUrl());
  launch.search = new URLSearchParams([
    ["user", `learner-${crypto.randomUUID()}`],
    ["link", PORTABLE_RESOURCE_LINK],
    ["role", "Learner"],
  ]).toString();
  await page.goto(launch.href);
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
  const scripts = directives(policy ?? "").get("script-src") ?? [];
  expect(scripts).toEqual(expect.arrayContaining([...FRAME_SCRIPT_HASHES]));
  expect(scripts).toContainEqual(expect.stringMatching(/\/v1\/assets\/$/u));
  expect(scripts).not.toContain("'unsafe-inline'");

  const token = await page.locator("provatia-player").getAttribute("token");
  if (token === null) {
    throw new Error("the player page holds no candidate session token");
  }
  const client = await CandidateClient.connect({
    baseUrl: kernelUrl(),
    candidateSessionToken: token,
  });
  await expect
    .poll(
      async () => {
        const item = await client.item();
        return [
          item.responses["RESPONSE" as keyof typeof item.responses],
          item.portable_custom_interactions[0]?.state,
        ];
      },
      { timeout: 30_000 },
    )
    .toEqual([{ base: { integer: 2 } }, "2"]);
});
