import { expect, test } from "@playwright/test";
import {
  testAccessibility,
  wcagFailures,
} from "@provatia/browser-testing/gallery-tests";

import { ACCEPTED_INCOMPLETE } from "../wcag.ts";
import { GALLERY, showStory } from "./stories.ts";

/** player/accessibility#Gallery checked against WCAG 2.2 */
testAccessibility(GALLERY, showStory, ACCEPTED_INCOMPLETE);

test("text of too little contrast is reported", async ({ page }) => {
  await page.setContent(
    `<!doctype html><html lang="en"><title>Contrast</title><main><p style="color: #bbbbbb; background: #ffffff">Phobos</p></main></html>`,
  );
  expect(await wcagFailures(page, ACCEPTED_INCOMPLETE)).toEqual([
    { rule: "color-contrast", outcome: "violation", targets: ['["p"]'] },
  ]);
});

test("a single character of too little contrast is reported, also in a formula", async ({
  page,
}) => {
  await page.setContent(
    `<!doctype html><html lang="en"><title>Contrast</title><main style="color: #bbbbbb; background: #ffffff"><p>P</p><math><mi>x</mi></math></main></html>`,
  );
  expect(await wcagFailures(page, ACCEPTED_INCOMPLETE)).toEqual([
    {
      rule: "color-contrast",
      outcome: "incomplete",
      targets: ['["p"]', '["mi"]'],
    },
  ]);
});

test("text whose contrast axe-core cannot measure is reported, but for that of drawings and formulas", async ({
  page,
}) => {
  await page.setContent(
    `<!doctype html><html lang="en"><title>Contrast</title><main><p id="character" style="background-image: linear-gradient(#ffffff, #000000)">P</p><p id="arrow">→</p><div style="position: relative"><img alt="" width="200" height="50" src="data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg'/%3E"><p id="over-image" style="position: absolute; inset: 0; margin: 0">Phobos</p></div></main></html>`,
  );
  expect(await wcagFailures(page, ACCEPTED_INCOMPLETE)).toEqual([
    {
      rule: "color-contrast",
      outcome: "incomplete",
      targets: ['["#character"]', '["#arrow"]', '["#over-image"]'],
    },
  ]);
});

test("text of too little contrast inside a component's shadow root in a story is reported", async ({
  page,
}) => {
  await showStory(page, "shell-navigation--default", "light");
  await page
    .locator("#storybook-root provatia-navigation")
    .evaluate((navigation) => {
      const planted = document.createElement("p");
      planted.textContent = "Phobos";
      planted.style.color = "#bbbbbb";
      planted.style.background = "#ffffff";
      navigation.shadowRoot?.append(planted);
    });
  expect(await wcagFailures(page, ACCEPTED_INCOMPLETE)).toEqual([
    {
      rule: "color-contrast",
      outcome: "violation",
      targets: ['[["provatia-navigation","p"]]'],
    },
  ]);
});
