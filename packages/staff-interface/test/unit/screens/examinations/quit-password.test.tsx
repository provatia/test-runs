import type { QuitPassword as Read } from "@provatia/platform-client";
import { expect, test } from "vitest";

import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import { QuitPassword } from "../../../../src/screens/examinations/quit-password.tsx";
import {
  answerRequests,
  buttonOf,
  press,
  refused,
  shownButton,
  showScreen,
} from "../../../support.tsx";

const WORDS = EXAMINATIONS.quitPassword;
const PASSWORD = "k7m2-qxr9-4tnd";

/** platform/staff-interface/examinations#Password hidden again */
test("the quit password is asked for at a press, and hidden at the next", async () => {
  const asked = answerRequests(
    () => ({ quit_password: PASSWORD }) satisfies Read,
  );
  const { host } = showScreen(<QuitPassword id="exm_1" />);
  expect(host.textContent).toContain(WORDS.description);
  expect(asked()).toEqual([]);

  press(buttonOf(host, WORDS.show));

  await expect
    .poll(() => host.querySelector("[role=status]")?.textContent)
    .toBe(PASSWORD);
  expect(asked()).toEqual([
    "/v1/examinations/exm_1/safe-exam-browser-quit-password",
  ]);

  press(await shownButton(host, WORDS.hide));

  await expect.poll(() => host.innerHTML).not.toContain(PASSWORD);
  expect(buttonOf(host, WORDS.show)).toBeDefined();
});

test("a quit password whose key is lost says so", async () => {
  answerRequests(() => refused(409, "no_quit_password"));
  const { host } = showScreen(<QuitPassword id="exm_1" />);

  press(buttonOf(host, WORDS.show));

  await expect
    .poll(() => host.querySelector("[role=alert]")?.textContent)
    .toBe(WORDS.lost);
});
