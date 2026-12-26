/**
 * Pages of a built interface answered without a service: the files of the
 * build, and answers of the assessment platform and of the kernel that a
 * test gives, so that a page shows the same on any machine.
 */
import { fileURLToPath } from "node:url";
import type { Page } from "@playwright/test";
import type { Answer } from "@provatia/platform-client";

/** Why the assessment platform refuses a request. */
type Problem = NonNullable<
  Extract<Answer<unknown>, { readonly ok: false }>["problem"]
>;

/**
 * An answer: what it holds, a refusal, the address of a file to send, or none
 * for as long as it is asked.
 */
export type StandInAnswer = object | "never";

/**
 * The answers by method and path, such as `POST /v1/entry`; one that the
 * query decides is given the address asked for.
 */
export type Answers = Readonly<
  Record<string, StandInAnswer | ((address: URL) => StandInAnswer)>
>;

/** The refusal `code` of the assessment platform, with what it adds. */
export function refusal(
  status: number,
  code: Problem["code"],
  more: Partial<Problem> = {},
): Problem {
  return {
    type: "about:blank",
    title: "Refused",
    status,
    code,
    detail: "refused",
    ...more,
  };
}

/** The headers by which the kernel lets a page of another origin read it. */
const CROSS_ORIGIN = {
  "Access-Control-Allow-Origin": "*",
  "Access-Control-Allow-Headers": "*",
  "Access-Control-Allow-Methods": "*",
};

/**
 * Has `page` answered with the file `fileAt` gives for a path, and else with
 * `answers`. A request that none of them answers stays open, as a wait for
 * a change does; the returned function lists those requests.
 */
export async function answerWith(
  page: Page,
  fileAt: (path: string) => URL | undefined,
  answers: Answers,
): Promise<() => readonly string[]> {
  const unanswered: string[] = [];
  await page.route("**/*", async (route) => {
    const request = route.request();
    const address = new URL(request.url());
    const file = fileAt(address.pathname);
    if (file !== undefined) {
      await route.fulfill({ path: fileURLToPath(file) });
      return;
    }
    if (request.method() === "OPTIONS") {
      await route.fulfill({ headers: CROSS_ORIGIN });
      return;
    }
    const asked = `${request.method()} ${address.pathname}`;
    const given = answers[asked];
    if (given === undefined) {
      unanswered.push(asked);
      return;
    }
    const answer =
      typeof given === "function"
        ? (given as (address: URL) => StandInAnswer)(address)
        : given;
    if (answer instanceof URL) {
      await route.fulfill({
        path: fileURLToPath(answer),
        headers: CROSS_ORIGIN,
      });
    } else if (answer !== "never") {
      const isRefusal = "code" in answer && "detail" in answer;
      await route.fulfill({
        status: isRefusal ? (answer as Problem).status : 200,
        // What is changed is sent with the tag it was read with.
        headers: { ...CROSS_ORIGIN, ETag: '"1"' },
        contentType: isRefusal
          ? "application/problem+json"
          : "application/json",
        body: JSON.stringify(answer),
      });
    }
  });
  return () => unanswered;
}
