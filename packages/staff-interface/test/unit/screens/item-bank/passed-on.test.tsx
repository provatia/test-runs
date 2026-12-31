/** The files that the platform passes on to the kernel. */
import { expect, onTestFinished, test, vi } from "vitest";

import { ENGLISH } from "../../../../src/locales/english.ts";
import { ImportPackage } from "../../../../src/screens/item-bank/import.tsx";
import {
  answerRequests,
  buttonOf,
  chooseFile,
  heldAnswer,
  press,
  showScreen,
} from "../../../support.tsx";
import { chooseFile as choosePicture, open } from "./question/support.tsx";

/**
 * Has the file that `send` sends to `path` answered with `stored` once it has
 * been on its way for 21 minutes.
 */
async function answeredAfter21Minutes(
  path: string,
  stored: unknown,
  show: () => Promise<HTMLElement>,
  send: (host: HTMLElement) => unknown,
): Promise<HTMLElement> {
  const sent = heldAnswer();
  const requests = answerRequests((asked) =>
    asked === path ? sent.answer : { data: [] },
  );
  const host = await show();
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  onTestFinished(() => {
    vi.useRealTimers();
  });
  await send(host);
  await expect.poll(requests).toContain(path);
  await vi.advanceTimersByTimeAsync(21 * 60_000);
  await sent.give(stored, { status: 201 });
  return host;
}

test("a package that the kernel has after 21 minutes is listed", async () => {
  const content = {
    id: "itm_1",
    kind: "item",
    qti_identifier: "mars",
    title: "Mars",
    version: 1,
    companion_materials: [],
    unchanged: false,
  };
  const host = await answeredAfter21Minutes(
    "/v1/packages",
    { content: [content] },
    () => Promise.resolve(showScreen(<ImportPackage />).host),
    async (shown) => {
      const submit = buttonOf(shown, ENGLISH.files.import);
      await chooseFile(submit, "package.zip");
      press(submit);
    },
  );
  await expect
    .poll(() => host.querySelector("section li")?.textContent)
    .toContain("Mars");
});

test("a picture that the kernel has after 21 minutes stands in the text", async () => {
  const host = await answeredAfter21Minutes(
    "/v1/question-files",
    { root: "root_1", path: "mars.png" },
    async () => (await open()).host,
    (shown) => {
      choosePicture(shown.querySelector("#question-text"), "mars.png");
    },
  );
  await expect
    .poll(() =>
      host.querySelector("#question-text img:not(.ProseMirror-separator)"),
    )
    .not.toBeNull();
});
