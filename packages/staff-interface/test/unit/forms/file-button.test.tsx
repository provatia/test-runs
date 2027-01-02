/** The button that saves a file, and what it says while the file does not come. */
import { expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import { Popover } from "../../../src/components/index.ts";
import { FileButton, saveFile } from "../../../src/forms/file-button.tsx";
import { ENGLISH } from "../../../src/locales/english.ts";
import {
  answerRequests,
  savedFiles,
  shownButton,
  showScreen,
} from "../../support.tsx";

/** The button of a file that a `POST` asks for. */
const REPORTS = (
  <FileButton label="Download" path="/v1/reports" body={{}} name="reports" />
);

/** platform/staff-interface/examinations#Class with a slash in its name */
test("a file is saved with a hyphen for what its name may not hold", () => {
  const files = savedFiles();
  saveFile(new Blob(), "results XI/2: Kimia.xlsx");
  expect(files.map(({ name }) => name)).toEqual(["results XI-2 - Kimia.xlsx"]);
});

/** The refusal of a download, asked for again after `seconds` where given. */
const busy = (seconds?: number) =>
  Response.json(
    { status: 503, code: "temporarily_unavailable", detail: "busy" },
    {
      status: 503,
      headers: {
        "Content-Type": "application/problem+json",
        ...(seconds === undefined ? {} : { "Retry-After": `${seconds}` }),
      },
    },
  );

/** platform/staff-interface/loading#Slow or lost connection */
test("a file that has not come after a second is said to be awaited", async () => {
  answerRequests(() => new Promise(() => undefined));
  const { host } = showScreen(REPORTS);
  (await shownButton(host, "Download")).click();
  await expect
    .poll(() => host.textContent, { timeout: 3000 })
    .toContain(ENGLISH.fetching);
});

/** platform/staff-interface/loading#Results while others are read */
test("a file for which the platform has no room is asked for again when it says so, with nothing pressed, also one asked for with a body", async () => {
  const saved = vi
    .spyOn(HTMLAnchorElement.prototype, "click")
    .mockReturnValue(undefined);
  const answers = [busy(1), {}];
  const asked = answerRequests(() => answers.shift());
  const { host } = showScreen(REPORTS);
  (await shownButton(host, "Download")).click();
  await expect.poll(() => saved.mock.calls.length, { timeout: 3000 }).toBe(1);
  expect(asked()).toHaveLength(2);
});

/** platform/staff-interface/loading#Download that breaks off */
test("a file that did not arrive whole is said to be so, and not that nothing answers", async () => {
  const broken = new ReadableStream({
    pull(controller) {
      controller.error(new TypeError("network error"));
    },
  });
  answerRequests(() => new Response(broken));
  const files = savedFiles();
  const { host } = showScreen(REPORTS);
  (await shownButton(host, "Download")).click();
  await expect
    .poll(() => host.querySelector("[role=alert]")?.textContent)
    .toBe(ENGLISH.fileCutShort);
  expect(files).toEqual([]);
});

/** platform/staff-interface/loading#File refused after its menu is closed */
test("the menu of a file that is refused after it was closed opens again and says why", async () => {
  const { promise, resolve } = Promise.withResolvers<Response>();
  answerRequests(() => promise);
  const { host } = showScreen(<Popover label="More">{REPORTS}</Popover>);
  const menu = () => host.querySelector("[popover]")?.matches(":popover-open");
  (await shownButton(host, "More")).click();
  (await shownButton(host, "Download")).click();
  await userEvent.keyboard("{Escape}");
  await expect.poll(menu).toBe(false);

  resolve(busy());

  await expect.poll(menu).toBe(true);
  expect(host.querySelector("[role=alert]")?.textContent).toContain(
    ENGLISH.problems.temporarily_unavailable,
  );
});
