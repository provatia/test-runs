/**
 * The stories of the shell, each text of which is one word: what a language
 * with long words, or a font wider than that of the gallery, makes of them.
 */
import { layoutFindings } from "@provatia/browser-testing/layout";
import { allThroughShadowRoots } from "@provatia/browser-testing/shadow-roots";
import "@provatia/tokens/tokens.css";
import { expect, onTestFinished, test } from "vitest";

import { SHELL_STORIES } from "../../shell-stories.ts";
import { resizeViewport } from "../../viewport.ts";

/** player/design-system#Word wider than the screen */
test.for(SHELL_STORIES)(
  "$name breaks each word that is wider than a phone, at twice the size of the text",
  async ({ show }) => {
    await resizeViewport(320, 640);
    const { style } = document.documentElement;
    style.fontSize = "200%";
    onTestFinished(() => {
      style.fontSize = "";
    });
    await show();
    const texts = allThroughShadowRoots(document.body, ":not(style)")
      .flatMap(({ childNodes }) => [...childNodes])
      .filter((node) => node instanceof Text);
    expect(texts.some(({ data }) => data.trim() !== "")).toBe(true);
    for (const text of texts) {
      text.data = text.data.replaceAll(/\s/g, "");
    }
    expect(layoutFindings()).toEqual([]);
  },
);
