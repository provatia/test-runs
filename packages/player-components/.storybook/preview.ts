import { VARIANTS } from "@provatia/tokens";
import "@provatia/tokens/tokens.css";
import type { Preview } from "@storybook/web-components-vite";

import { inEnglish } from "../gallery/support.ts";
import "../src/index.ts";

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
      const shown = story() as Element;
      inEnglish(shown);
      frame.append(shown);
      return frame;
    },
  ],
};

export default PREVIEW;
