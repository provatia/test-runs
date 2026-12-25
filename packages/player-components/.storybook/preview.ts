import { VARIANTS } from "@provatia/tokens";
import "@provatia/tokens/tokens.css";
import type { Preview } from "@storybook/web-components-vite";

import "../src/index.ts";
import { ENGLISH } from "../src/locales/index.ts";
import type { Locale } from "../src/locales/locale.ts";
import { LocalizedElement } from "../src/localized-element.ts";

/**
 * Gives each component of `shown` that its story gives no locale the English
 * one, as a host gives the components it places.
 */
function inEnglish(shown: Node): void {
  const elements =
    shown instanceof Element ? [shown, ...shown.querySelectorAll("*")] : [];
  for (const element of elements) {
    if (
      element instanceof LocalizedElement &&
      (element.locale as Locale | undefined) === undefined
    ) {
      element.locale = ENGLISH;
    }
  }
}

const PREVIEW: Preview = {
  tags: ["autodocs"],
  globalTypes: {
    variant: {
      description: "Variant of the default theme",
      toolbar: { title: "Variant", items: [...VARIANTS], dynamicTitle: true },
    },
  },
  initialGlobals: { variant: "light" },
  decorators: [
    (story, { globals, parameters }) => {
      // With the layout "none", a story stands as wide as in the player.
      document.body.style.margin = "0";
      const frame = document.createElement("div");
      frame.dataset["provatiaVariant"] = String(globals["variant"]);
      frame.style.background = "var(--provatia-semantic-color-surface-default)";
      if (parameters["layout"] !== "fullscreen") {
        frame.style.padding = "var(--provatia-semantic-space-inset-region)";
      }
      const shown = story() as Node;
      inEnglish(shown);
      frame.append(shown);
      return frame;
    },
  ],
};

export default PREVIEW;
