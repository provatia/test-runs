import {
  cpSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { openHostPage } from "@provatia/browser-testing/host-page";
import {
  deliverPackage,
  importedTest,
  startAttempt,
  TEMPLATES,
} from "@provatia/kernel-testing/management";

import {
  heldContent,
  importPackage,
  result,
  retrieveTest,
} from "./management.ts";
import {
  answerSum,
  choose,
  endTest,
  moveNext,
  productOperand,
  secondsLeft,
  sumOperands,
} from "./player-page.ts";
import { refusal } from "./refusals.ts";

/**
 * A PNP document that adds a minute to every maximum time of the attempt,
 * which leaves the timed section 62 s.
 */
const MINUTE_ADDED =
  '<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0"><additional-testing-time><fixed-minutes>1</fixed-minutes></additional-testing-time></access-for-all-pnp>';

/** A PNP document whose zoom amount, `large`, is not a number. */
const ZOOM_NOT_A_NUMBER =
  '<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0"><magnification><all-content zoom-amount="large"/></magnification></access-for-all-pnp>';

/** The answer the essay item receives. */
const ESSAY = "Its dust holds iron oxide.";

/**
 * kernel/content-repository#Package with one invalid item
 */
test("importing a package with one invalid item stores nothing and names the item", async () => {
  const held = await importedTest(TEMPLATES);
  const contentBefore = await heldContent();
  const testBefore = await retrieveTest(held);

  const directory = mkdtempSync(join(tmpdir(), "provatia-templates-"));
  try {
    cpSync(TEMPLATES.directory, directory, { recursive: true });
    const item = join(directory, "items", "moons.xml");
    writeFileSync(
      item,
      readFileSync(item, "utf8").replace(
        '<qti-choice-interaction response-identifier="RESPONSE"',
        '<qti-choice-interaction response-identifier="UNDECLARED"',
      ),
    );
    const refused = await refusal(importPackage(directory));
    expect([refused.status, refused.code]).toEqual([422, "invalid_content"]);
    expect(refused.problem?.["errors"]).toEqual([
      expect.objectContaining({ file: "items/moons.xml" }),
    ]);
  } finally {
    rmSync(directory, { recursive: true });
  }

  expect(await heldContent()).toEqual(contentBefore);
  expect(await retrieveTest(held)).toEqual(testBefore);
});

/**
 * qti/item-processing#Template default from the test
 * qti/test-processing#Elapsed section maximum
 */
test("without a PNP document, a wrong sum keeps the next item, the timed section of 2 s ends unanswered, and the result holds the drawn values", async ({
  page,
}) => {
  const delivery = await deliverPackage(TEMPLATES);
  const { attempt, candidateSessionToken } = await startAttempt(
    delivery,
    `plain-${Date.now()}`,
  );
  await openHostPage(page, candidateSessionToken);
  const { a, b } = await sumOperands(page);
  expect(a).toBe(5);
  await answerSum(page, candidateSessionToken, a + b + 1);
  await moveNext(page);

  await expect(page.getByText("How many moons does Mars have?")).toBeVisible();
  await choose(page, "Two");
  await moveNext(page);
  const c = await productOperand(page);
  await page.getByRole("textbox").fill(String(c * 2));
  await moveNext(page);

  await expect(page.getByText("Which moon of Mars is larger?")).toBeVisible();
  expect(
    await secondsLeft(candidateSessionToken, "LARGER", "S2"),
  ).toBeLessThanOrEqual(2);
  // The section's 2 s elapse, and the kernel moves the candidate on.
  await expect(page.getByText("Why is Mars red?")).toBeVisible();
  await page.getByRole("textbox").fill(ESSAY);
  await endTest(page);

  const plain = await result(attempt);
  expect(plain.status).toBe("pending_external_scoring");
  expect(plain.pnp_document).toBeUndefined();
  expect(plain.items.map(({ key }) => key)).toEqual([
    "SUM",
    "MOONS",
    "PRODUCT",
    "LARGER",
    "ESSAY",
  ]);
  const [sum, moons, product, larger, essay] = plain.items;
  expect(sum?.template_values).toEqual({
    A: { base: { integer: 5 } },
    B: { base: { integer: b } },
  });
  expect(sum?.responses).toEqual({
    RESPONSE: { base: { integer: a + b + 1 } },
  });
  expect(sum?.outcomes["SCORE"]).toEqual({ base: { float: 0 } });
  expect(moons?.outcomes["SCORE"]).toEqual({ base: { float: 1 } });
  expect(product?.template_values).toEqual({ C: { base: { integer: c } } });
  expect(product?.outcomes["SCORE"]).toEqual({ base: { float: 1 } });
  expect(larger?.responses).toEqual({ RESPONSE: { base: null } });
  expect(essay?.responses).toEqual({ RESPONSE: { base: { string: ESSAY } } });
});

test("with a PNP document that adds a minute, a right sum branches past the next item, the timed section has 62 s, and the result returns the document", async ({
  page,
}) => {
  const delivery = await deliverPackage(TEMPLATES);
  const { attempt, candidateSessionToken } = await startAttempt(
    delivery,
    `accommodated-${Date.now()}`,
    MINUTE_ADDED,
  );
  await openHostPage(page, candidateSessionToken);
  const { a, b } = await sumOperands(page);
  await answerSum(page, candidateSessionToken, a + b);
  await moveNext(page);

  const c = await productOperand(page);
  await page.getByRole("textbox").fill(String(c * 2));
  await moveNext(page);
  await expect(page.getByText("Which moon of Mars is larger?")).toBeVisible();
  const left = await secondsLeft(candidateSessionToken, "LARGER", "S2");
  expect(left).toBeGreaterThan(60);
  expect(left).toBeLessThanOrEqual(62);
  await choose(page, "Phobos");
  await moveNext(page);
  await expect(page.getByText("Why is Mars red?")).toBeVisible();
  await page.getByRole("textbox").fill(ESSAY);
  await endTest(page);

  const accommodated = await result(attempt);
  expect(accommodated.pnp_document).toBe(MINUTE_ADDED);
  expect(accommodated.items.map(({ key }) => key)).toEqual([
    "SUM",
    "PRODUCT",
    "LARGER",
    "ESSAY",
  ]);
  const [sum, product, larger] = accommodated.items;
  expect(sum?.responses).toEqual({ RESPONSE: { base: { integer: a + b } } });
  expect(sum?.outcomes["SCORE"]).toEqual({ base: { float: 1 } });
  expect(product?.outcomes["SCORE"]).toEqual({ base: { float: 1 } });
  expect(larger?.responses).toEqual({
    RESPONSE: { base: { identifier: "ChoiceA" } },
  });
  expect(larger?.outcomes["SCORE"]).toEqual({ base: { float: 1 } });
});

/** kernel/accommodations#Invalid document */
test("an attempt started with an invalid PNP document is refused, naming the line and column of the zoom amount", async () => {
  const delivery = await deliverPackage(TEMPLATES);
  const refused = await refusal(
    startAttempt(delivery, `invalid-${Date.now()}`, ZOOM_NOT_A_NUMBER),
  );
  expect([refused.status, refused.code]).toEqual([422, "invalid_request"]);
  expect(refused.problem?.["errors"]).toEqual([
    expect.objectContaining({
      field: "/pnp_document",
      line: 1,
      column: ZOOM_NOT_A_NUMBER.indexOf("zoom-amount") + 1,
    }),
  ]);
});
