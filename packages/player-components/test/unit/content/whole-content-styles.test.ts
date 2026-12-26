import { expect, test } from "vitest";

import { adoptable } from "../../../src/content/content-styles.ts";
import { CONTENT_STYLES } from "../../../src/content/whole-content-styles.ts";

test("a page that takes the content styles shows every shared class at once", () => {
  const host = document.createElement("div");
  const root = host.attachShadow({ mode: "open" });
  root.adoptedStyleSheets = CONTENT_STYLES.map(adoptable);
  const [centred, underlined] = ["qti-align-center", "qti-underline"].map(
    (name) => {
      const text = document.createElement("p");
      text.className = name;
      root.append(text);
      return getComputedStyle(text);
    },
  );
  document.body.append(host);
  expect(centred?.textAlign).toBe("center");
  expect(underlined?.textDecorationLine).toBe("underline");
});
