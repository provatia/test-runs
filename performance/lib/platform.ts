/**
 * What the checks prepare in the assessment platform: an organisation, an
 * administrator signed in, whose session `asStaff` sends, and a published
 * examination.
 */
import type {
  ItemView,
  QtiValue,
  ResponseId,
  SaveId,
  SaveResponses,
} from "@provatia/kernel-client";
import { enter, start } from "@provatia/platform-testing/candidates";
import {
  type Entry,
  forEachOf,
  publishExamination as publish,
  type Published,
} from "@provatia/platform-testing/examinations";
import { enrollWithLink } from "@provatia/platform-testing/staff-members";
import { signInForTests } from "@provatia/platform-testing/staff-session";

import { ADDRESSES, compose } from "./environment.ts";
import { prepareTenant, send } from "./kernel.ts";

/** What the platform's command `args` prints, given `input`. */
function command(args: readonly string[], input = ""): Promise<string> {
  return compose(["exec", "-T", "platform", "provatia-platform", ...args], {
    input,
  });
}

/**
 * Creates an organisation, and signs an administrator of it in, whose email
 * address, unique on the instance, names the organisation.
 */
async function signIn(): Promise<void> {
  const { credential } = await prepareTenant();
  const organization = await command(
    ["organization", "create", "--name", "Performance"],
    credential,
  );
  const emailAddress = `administrator.${organization}@example.org`;
  const link = await command([
    ...["staff", "create-administrator", "--organization", organization],
    ...["--email-address", emailAddress, "--display-name", "Rina Halim"],
  ]);
  process.env["PROVATIA_PLATFORM_PUBLIC_URL"] = `${ADDRESSES.platform}/`;
  await signInForTests(await enrollWithLink(new URL(link), emailAddress));
}

/**
 * Signs in, and publishes an open examination with `count` entries, as
 * `@provatia/platform-testing` does with `settings` and `archive`.
 */
export async function publishExamination(
  ...asked: Parameters<typeof publish>
): Promise<Published> {
  await signIn();
  return publish(...asked);
}

/** The entry tokens of the candidates who enter the codes of `entries`. */
export function entryTokens(entries: readonly Entry[]): Promise<string[]> {
  return forEachOf(entries, ({ accessCode }) =>
    enter(ADDRESSES.platform, accessCode),
  );
}

/**
 * Has the candidate of each of `entries`, admitted on entry, start the
 * attempt, give `response` to the item shown first, if they have one, and
 * end it.
 */
export async function completeAttempts(
  entries: readonly (Entry & { readonly response?: QtiValue })[],
): Promise<void> {
  await forEachOf(entries, async ({ accessCode, response }) => {
    const access = await start(
      ADDRESSES.platform,
      await enter(ADDRESSES.platform, accessCode),
    );
    const token = String(access["candidate_session_token"]);
    const attempt = `/v1/attempts/${String(access["attempt"])}`;
    if (response !== undefined) {
      const { item, revision } = (await send(
        token,
        "GET",
        `${attempt}/item`,
      )) as unknown as ItemView;
      await send(token, "POST", `${attempt}/items/${item}/responses`, {
        save: "1" as SaveId,
        revision,
        responses: { ["RESPONSE" as ResponseId]: response },
      } satisfies SaveResponses);
    }
    await send(token, "POST", `${attempt}/end`);
  });
}
