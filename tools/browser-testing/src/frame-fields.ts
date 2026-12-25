/**
 * A touch of the field a portable custom interaction shows in its frame,
 * which the page cannot reach into, since the frame's origin is opaque: a
 * command of a Vitest project, run in Node.js, where Playwright reaches
 * into the frame.
 */
import { withinWait } from "@provatia/kernel-testing/waits";
import type { BrowserCommand } from "vitest/node";

/** The frame's global that settles once the field takes the click. */
declare global {
  var provatiaFieldClicked: Promise<void> | undefined;
}

/**
 * Touches the screen at the centre of the first `input` or `textarea` of
 * the frame of a document given as `srcdoc` that the test's page shows, and
 * lifts the finger, as the Chrome DevTools Protocol's
 * `Input.dispatchTouchEvent` does; resolves once the browser has dispatched
 * the click that follows, which places the caret.
 */
const tapFrameField: BrowserCommand = async (context) => {
  const { page } = context;
  const shown = (await context.frame())
    .childFrames()
    .find((child) => child.url() === "about:srcdoc");
  if (shown === undefined) {
    throw new Error("no frame of the page shows a document of its own");
  }
  const field = shown.locator("input, textarea").first();
  await field.scrollIntoViewIfNeeded();
  const box = await field.boundingBox();
  if (box === null) {
    throw new Error("the frame shows no field");
  }
  await field.evaluate((element) => {
    globalThis.provatiaFieldClicked = new Promise((resolve) => {
      element.addEventListener(
        "click",
        () => {
          resolve();
        },
        { once: true },
      );
    });
  });
  const session = await page.context().newCDPSession(page);
  try {
    await session.send("Input.dispatchTouchEvent", {
      type: "touchStart",
      touchPoints: [{ x: box.x + box.width / 2, y: box.y + box.height / 2 }],
    });
    await session.send("Input.dispatchTouchEvent", {
      type: "touchEnd",
      touchPoints: [],
    });
  } finally {
    await session.detach();
  }
  await withinWait(
    "the click on the frame's field",
    shown.evaluate(() => globalThis.provatiaFieldClicked),
  );
};

/** The commands, for the configuration of the project. */
export const FRAME_FIELD_COMMANDS = { tapFrameField };

declare module "vitest/browser" {
  interface BrowserCommands {
    /** Touches the field a frame of the test's page shows. */
    tapFrameField: () => Promise<void>;
  }
}
