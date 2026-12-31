import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { SaveCommentEvent } from "../../../src/index.ts";
import "../../../src/shell/later-components.ts";
import {
  ENGLISH_LATER,
  INDONESIAN,
  INDONESIAN_LATER,
} from "../../../src/locales/index.ts";
import { placeInPage } from "../../placed-item.ts";

test("the comment component asks to save the field's text, and shows the comment saved with a status, in the locale's words", async () => {
  const element = document.createElement("provatia-comment");
  element.locale = INDONESIAN;
  placeInPage(element);
  await element.updateComplete;
  const asked: string[] = [];
  element.addEventListener(SaveCommentEvent.type, (event) => {
    asked.push(event.comment);
  });
  const field = element.shadowRoot?.querySelector("textarea");
  if (field == null) {
    throw new Error("the comment component shows no field");
  }
  const status = element.shadowRoot?.querySelector('[role="status"]');
  expect(status?.textContent.trim()).toBe("");
  await userEvent.fill(field, "Check units");
  element.shadowRoot?.querySelector("button")?.click();
  expect(asked).toEqual(["Check units"]);
  element.comment = "Check units";
  await element.updateComplete;
  expect(status?.textContent.trim()).toBe(INDONESIAN_LATER.comment.saved);
  expect(field.value).toBe("Check units");
  expect(element.shadowRoot?.querySelector("label")?.textContent).toBe(
    INDONESIAN_LATER.comment.label,
  );
});

test("the saved status clears while the field holds a text other than the comment saved", async () => {
  const element = document.createElement("provatia-comment");
  element.comment = "Check units";
  placeInPage(element);
  await element.updateComplete;
  const field = element.shadowRoot?.querySelector("textarea");
  if (field == null) {
    throw new Error("the comment component shows no field");
  }
  const status = element.shadowRoot?.querySelector('[role="status"]');
  expect(status?.textContent.trim()).toBe(ENGLISH_LATER.comment.saved);
  await userEvent.fill(field, "Check the units");
  await element.updateComplete;
  expect(status?.textContent.trim()).toBe("");
  await userEvent.fill(field, "Check units");
  await element.updateComplete;
  expect(status?.textContent.trim()).toBe(ENGLISH_LATER.comment.saved);
});

test("a text the candidate leaves in the field is asked to be saved once, and again when it was refused", async () => {
  const element = document.createElement("provatia-comment");
  placeInPage(element);
  await element.updateComplete;
  const asked: string[] = [];
  element.addEventListener(SaveCommentEvent.type, (event) => {
    asked.push(event.comment);
  });
  const field = element.shadowRoot?.querySelector("textarea");
  const save = element.shadowRoot?.querySelector("button");
  if (field == null || save == null) {
    throw new Error("the comment component shows no field or no control");
  }
  await userEvent.click(field);
  await userEvent.keyboard("Check units");
  await userEvent.tab();
  expect(asked).toEqual(["Check units"]);
  await userEvent.click(save);
  expect(asked).toEqual(["Check units"]);
  element.refused = true;
  await element.updateComplete;
  await userEvent.click(save);
  expect(asked).toEqual(["Check units", "Check units"]);
});

test("what the candidate types on while a comment is being saved stays in the field, and is saved in turn", async () => {
  const element = document.createElement("provatia-comment");
  placeInPage(element);
  await element.updateComplete;
  const asked: string[] = [];
  element.addEventListener(SaveCommentEvent.type, (event) => {
    asked.push(event.comment);
  });
  const field = element.shadowRoot?.querySelector("textarea");
  if (field == null) {
    throw new Error("the comment component shows no field");
  }
  await userEvent.click(field);
  await userEvent.keyboard("Check units");
  element.shadowRoot?.querySelector("button")?.click();
  await userEvent.keyboard(", and signs");
  element.comment = "Check units";
  await element.updateComplete;
  expect(field.value).toBe("Check units, and signs");
  expect(
    element.shadowRoot?.querySelector('[role="status"]')?.textContent.trim(),
  ).toBe("");
  await userEvent.tab();
  expect(asked).toEqual(["Check units", "Check units, and signs"]);
});

/** player/rendering#Arabic comment in an English interface */
test("a comment in Arabic runs from right to left, as it is written and once it is saved", async () => {
  const element = document.createElement("provatia-comment");
  placeInPage(element);
  await element.updateComplete;
  const field = element.shadowRoot?.querySelector("textarea");
  if (field == null) {
    throw new Error("the comment component shows no field");
  }
  expect(getComputedStyle(field).direction).toBe("ltr");
  await userEvent.fill(field, "هذا كتاب.");
  await element.updateComplete;
  expect(getComputedStyle(field).direction).toBe("rtl");
  element.comment = "هذا كتاب.";
  await element.updateComplete;
  expect(getComputedStyle(field).direction).toBe("rtl");
});

test("what the candidate types stays while the words of another language load", async () => {
  const element = document.createElement("provatia-comment");
  placeInPage(element);
  await element.updateComplete;
  const field = element.shadowRoot?.querySelector("textarea");
  if (field == null) {
    throw new Error("the comment component shows no field");
  }
  await userEvent.fill(field, "Check units");
  element.locale = INDONESIAN;
  await element.updateComplete;
  expect(element.shadowRoot?.querySelector("textarea")).toBe(field);
  expect(field.value).toBe("Check units");
  expect(element.shadowRoot?.querySelector("label")?.textContent).toBe(
    INDONESIAN_LATER.comment.label,
  );
});

/** player/shell#Comment left in its field while the attempt is suspended */
test("a text typed before the field took no change is asked to be saved as the candidate leaves it", async () => {
  const element = document.createElement("provatia-comment");
  placeInPage(element);
  await element.updateComplete;
  const asked: string[] = [];
  element.addEventListener(SaveCommentEvent.type, (event) => {
    asked.push(event.comment);
  });
  const field = element.shadowRoot?.querySelector("textarea");
  if (field == null) {
    throw new Error("the comment component shows no field");
  }
  await userEvent.click(field);
  await userEvent.keyboard("Check units");
  element.readOnly = true;
  await element.updateComplete;
  await userEvent.tab();
  expect(asked).toEqual(["Check units"]);
});

test("the host takes what it was not asked to save, once, also while the comment takes no change", async () => {
  const element = document.createElement("provatia-comment");
  element.comment = "Check";
  placeInPage(element);
  await element.updateComplete;
  expect(element.take()).toBeUndefined();
  const field = element.shadowRoot?.querySelector("textarea");
  if (field == null) {
    throw new Error("the comment component shows no field");
  }
  await userEvent.click(field);
  await userEvent.keyboard(" units");
  element.readOnly = true;
  await element.updateComplete;
  expect(element.take()).toBe("Check units");
  expect(element.take()).toBeUndefined();
});

test("a comment whose field is not shown yet is asked to be saved neither as nothing nor at all", async () => {
  const element = document.createElement("provatia-comment");
  element.comment = "Check units";
  const asked: string[] = [];
  element.addEventListener(SaveCommentEvent.type, (event) => {
    asked.push(event.comment);
  });
  placeInPage(element);
  element.save();
  expect(element.take()).toBeUndefined();
  await element.updateComplete;
  element.save();
  expect(asked).toEqual([]);
});

test("a text is asked to be saved again where another page has saved a different one since", async () => {
  const element = document.createElement("provatia-comment");
  placeInPage(element);
  await element.updateComplete;
  const asked: string[] = [];
  element.addEventListener(SaveCommentEvent.type, (event) => {
    asked.push(event.comment);
    element.comment = event.comment;
  });
  const field = element.shadowRoot?.querySelector("textarea");
  if (field == null) {
    throw new Error("the comment component shows no field");
  }
  await userEvent.fill(field, "Check units");
  element.save();
  await element.updateComplete;
  element.comment = "Check signs";
  await element.updateComplete;
  expect(field.value).toBe("Check signs");
  await userEvent.fill(field, "Check units");
  element.save();
  expect(asked).toEqual(["Check units", "Check units"]);
});
