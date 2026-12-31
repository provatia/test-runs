/** The page of a sign-in link. */
import { expect, onTestFinished, test } from "vitest";
import { page, userEvent } from "vitest/browser";

import { ENGLISH as ACCOUNT } from "../../../src/locales/account/english.ts";
import { ENGLISH } from "../../../src/locales/english.ts";
import { SignInLink } from "../../../src/screens/sign-in-link.tsx";
import { answerRequests, refused, showScreen } from "../../support.tsx";

const WORDS = ACCOUNT.signInLink;

/** platform/staff-interface/navigation#Enrolment whose answer is lost */
test("a code sent again after a proxy answered for the platform leads to the sign-in", async () => {
  let codes = 0;
  answerRequests((path) => {
    if (path.endsWith("/confirmation")) {
      codes += 1;
      return codes === 1
        ? new Response("<h1>502 Bad Gateway</h1>", { status: 502 })
        : refused(401, "unauthenticated");
    }
    return path.endsWith("/enrollment")
      ? {
          organization_name: "Northfield",
          roles: ["author"],
          secret: "ABCD",
          key_uri: "otpauth://totp/a?secret=ABCD",
        }
      : new Response(null, { status: 204 });
  });
  const { pathname } = window.location;
  history.replaceState(null, "", "/invitation#secret");
  onTestFinished(() => {
    history.replaceState(null, "", pathname);
  });
  showScreen(<SignInLink />);
  await userEvent.fill(
    page.getByLabelText(WORDS.password),
    "seventeen letters",
  );
  await userEvent.click(page.getByRole("button", { name: WORDS.continue }));

  // The sixth digit sends the code.
  await userEvent.fill(page.getByLabelText(ENGLISH.signIn.code), "123456");
  await expect
    .element(page.getByRole("alert"))
    .toHaveTextContent(ENGLISH.problems.temporarily_unavailable);
  expect(window.location.pathname).toBe("/invitation");

  await userEvent.click(
    page.getByRole("button", { name: ENGLISH.signIn.submit }),
  );
  await expect.poll(() => window.location.pathname).toBe("/");
});
