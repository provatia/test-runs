/**
 * The candidate's side of an attempt: what a candidate reads and does
 * in the player on the host page of `@provatia/browser-testing/host-page`,
 * through the elements a candidate sees, and what the kernel then holds of
 * it.
 */
import { expect, type Page } from "@playwright/test";
import { endTest as endAttempt } from "@provatia/browser-testing/end-test";
import {
  CandidateClient,
  type RemainingTime,
  type ResponseId,
} from "@provatia/kernel-client";
import { kernelUrl } from "@provatia/kernel-testing/environment";

/** The text the player shows once the candidate has ended the test. */
const COMPLETE = "All your answers are saved.";

/** Presses the navigation button `name` once the player offers it. */
async function pressOnceOffered(page: Page, name: string): Promise<void> {
  const button = page.getByRole("button", { name });
  await expect(button).not.toHaveAttribute("aria-disabled", "true");
  await button.click();
}

/** The candidate's client of the attempt `candidateSessionToken` is for. */
export function candidateClient(
  candidateSessionToken: string,
): Promise<CandidateClient> {
  return CandidateClient.connect({
    baseUrl: kernelUrl(),
    candidateSessionToken,
  });
}

/**
 * The operands the portable custom interaction of the sum item shows, once
 * it shows them: the template variables `A` and `B` it was constructed with.
 */
export async function sumOperands(
  page: Page,
): Promise<{ a: number; b: number }> {
  const operands = page
    .frameLocator("provatia-portable-custom-interaction iframe")
    .getByText(/^\d+ \+ \d+ =$/);
  await expect(operands).toBeVisible();
  const [a = "", b = ""] = (await operands.innerText()).match(/\d+/g) ?? [];
  return { a: Number(a), b: Number(b) };
}

/**
 * Types `sum` into the field of the sum item's portable custom interaction,
 * which reports it with `qti-interaction-changed`, and waits until the
 * kernel holds it as the response to `SUM`, as the attempt
 * `candidateSessionToken` is for reports it.
 */
export async function answerSum(
  page: Page,
  candidateSessionToken: string,
  sum: number,
): Promise<void> {
  await page
    .frameLocator("provatia-portable-custom-interaction iframe")
    .getByLabel("Sum")
    .fill(String(sum));
  const client = await candidateClient(candidateSessionToken);
  await expect
    .poll(async () => (await client.item()).responses["RESPONSE" as ResponseId])
    .toEqual({ base: { integer: sum } });
}

/**
 * The seconds left in the timed unit `identifier`, which holds the item
 * `item` of the attempt `candidateSessionToken` is for, once the kernel
 * presents that item.
 */
export async function secondsLeft(
  candidateSessionToken: string,
  item: string,
  identifier: string,
): Promise<number> {
  const client = await candidateClient(candidateSessionToken);
  let times: readonly RemainingTime[] = [];
  await expect
    .poll(async () => {
      const view = await client.item();
      times = view.remaining_times;
      return view.item;
    })
    .toBe(item);
  const time = times.find((unit) => unit.identifier === identifier);
  if (time === undefined) {
    throw new Error(`no maximum time applies to ${identifier}`);
  }
  return time.seconds;
}

/** The operand the product item prints, once it is shown. */
export async function productOperand(page: Page): Promise<number> {
  const question = page.getByText(/^What is \d+ times 2\?/);
  await expect(question).toBeVisible();
  return Number(/\d+/.exec(await question.innerText())?.[0]);
}

/** Selects the choice `label` of the item shown. */
export async function choose(page: Page, label: string): Promise<void> {
  await page.getByRole("radio", { name: label }).check();
}

/**
 * Moves to the next item once the player has carried out the candidate's
 * previous operation, while which it offers no move.
 */
export async function moveNext(page: Page): Promise<void> {
  await pressOnceOffered(page, "Next");
}

/** Waits until the player shows that the attempt is completed. */
export async function shownCompleted(page: Page): Promise<void> {
  await expect(page.getByText(COMPLETE)).toBeVisible();
}

/** Ends the test, and waits until the player shows it ended. */
export async function endTest(page: Page): Promise<void> {
  await endAttempt(page);
  await shownCompleted(page);
}
