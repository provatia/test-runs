import { expect, test } from "vitest";

import { frameDocument } from "../../../../src/interactions/portable-custom/frame-document.ts";
import { FRAME_SCRIPT_HASHES } from "../../../../src/interactions/portable-custom/frame-script-hashes.ts";

/** The hash source of `script`: its SHA-256 digest in UTF-8, in base64. */
async function hashSource(script: string): Promise<string> {
  const digest = await crypto.subtle.digest(
    "SHA-256",
    new TextEncoder().encode(script),
  );
  return `'sha256-${btoa(String.fromCharCode(...new Uint8Array(digest)))}'`;
}

test("the hashes are those of the scripts the frame's document holds inline", async () => {
  const document = new DOMParser().parseFromString(
    frameDocument(
      "https://kernel.example/v1/assets/grant/",
      new URL("https://kernel.example/"),
      { language: "en", direction: "ltr" },
    ),
    "text/html",
  );
  const scripts = [...document.querySelectorAll("script")].map(
    (script) => script.textContent,
  );
  expect(scripts).toHaveLength(2);
  expect(await Promise.all(scripts.map(hashSource))).toEqual(
    FRAME_SCRIPT_HASHES,
  );
});
