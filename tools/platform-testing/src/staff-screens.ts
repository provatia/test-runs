/**
 * The steps of a staff member on the staff interface's screens that the
 * suites in a browser share: signing in, entering a time in a date and time
 * field, and selecting words in a text editor.
 */
import {
  type APIRequestContext,
  type APIResponse,
  expect,
  type Locator,
  type Page,
} from "@playwright/test";

import { codeAfter } from "./authenticator.ts";
import { type Enrolled, PASSWORD } from "./staff-members.ts";

/**
 * Signs `enrolled` in on `page`, showing the sign-in screen, with the code
 * of the first time step after `step`; returns the step of that code once
 * a screen of the staff session shows.
 */
export async function signIn(
  page: Page,
  enrolled: Enrolled,
  step: number,
): Promise<number> {
  await page.goto("/");
  const { code, step: used } = await codeAfter(enrolled.key, step);
  await page.locator("input[name=email_address]").fill(enrolled.emailAddress);
  await page.locator("input[type=password]").fill(PASSWORD);
  await page.locator("input[type=password]").press("Enter");
  // A code is sent by itself once it is whole.
  await page.locator("input[name=code]").fill(code);
  await expect(page.locator('header a[href="/account"]')).toBeVisible();
  return used;
}

/** A time as a clock shows it. */
export interface ClockTime {
  readonly year: number;
  readonly month: number;
  readonly day: number;
  readonly hour: number;
  readonly minute: number;
}

/** `instant` as a clock in `timeZone` shows it. */
export function clockTime(instant: Date, timeZone: string): ClockTime {
  const parts = new Intl.DateTimeFormat("en-US", {
    timeZone,
    hourCycle: "h23",
    year: "numeric",
    month: "numeric",
    day: "numeric",
    hour: "numeric",
    minute: "numeric",
  }).formatToParts(instant);
  const part = (type: Intl.DateTimeFormatPartTypes) =>
    Number(parts.find((each) => each.type === type)?.value);
  return {
    year: part("year"),
    month: part("month"),
    day: part("day"),
    hour: part("hour"),
    minute: part("minute"),
  };
}

/** Enters the parts of `time` in the English date and time field labelled `label`. */
export async function fillTime(
  page: Page,
  label: string,
  { day, month, year, hour, minute }: Partial<ClockTime>,
): Promise<void> {
  const field = page.getByRole("group", { name: label });
  const parts = { Day: day, Month: month, Year: year, Hour: hour };
  for (const [part, entered] of Object.entries({ ...parts, Minute: minute })) {
    if (entered !== undefined) {
      await field.getByLabel(part).fill(String(entered));
    }
  }
}

/**
 * The answer to a change of the resource at `path` by the merge patch
 * `change`, sent by `request`, the requests of a page signed in, made on
 * the resource as a `GET` of it reads it now, as the platform's API asks.
 */
export async function changeThrough(
  request: APIRequestContext,
  origin: string,
  path: string,
  change: unknown,
): Promise<APIResponse> {
  const tag = (await request.get(path)).headers()["etag"];
  return request.patch(path, {
    headers: {
      Origin: origin,
      "Content-Type": "application/merge-patch+json",
      ...(tag === undefined ? {} : { "If-Match": tag }),
    },
    data: JSON.stringify(change),
  });
}

/**
 * Selects `words` in the text editor `text`, as a mouse drawn over them does,
 * and waits for the browser to tell the editor of it, which it does in a task
 * of its own.
 */
export async function selectWords(text: Locator, words: string): Promise<void> {
  await text.evaluate(async (field: HTMLElement, sought) => {
    field.focus();
    const nodes = document.createTreeWalker(field, NodeFilter.SHOW_TEXT);
    for (let node = nodes.nextNode(); node; node = nodes.nextNode()) {
      const at = node.textContent?.indexOf(sought) ?? -1;
      if (at >= 0) {
        const told = new Promise((resolve) => {
          document.addEventListener("selectionchange", resolve, {
            once: true,
          });
        });
        getSelection()?.setBaseAndExtent(node, at, node, at + sought.length);
        await told;
        return;
      }
    }
    throw new Error(`the text does not say ${sought}`);
  }, words);
}
