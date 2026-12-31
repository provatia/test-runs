/**
 * The styles the document of a portable custom interaction's frame computes,
 * and the width of its vertical scroll bar, which the page cannot read, since
 * the frame's origin is opaque, and a press that no candidate can make once
 * the frame is inert: commands of the Vitest project of portable custom
 * interactions, run in Node.js, where Playwright reaches into the frame.
 */
import type { Frame } from "playwright";
import type { BrowserCommand, BrowserCommandContext } from "vitest/node";

/**
 * The frame of a document given as `srcdoc` that the test's page shows;
 * throws where it shows none.
 */
async function shownFrame(context: BrowserCommandContext): Promise<Frame> {
  const shown = (await context.frame())
    .childFrames()
    .find((child) => child.url() === "about:srcdoc");
  if (shown === undefined) {
    throw new Error("no frame of the page shows a document of its own");
  }
  return shown;
}

/**
 * The computed values of the CSS properties `properties`, custom ones
 * included, of the first element that matches `selector`, the root unless
 * another is given, in the frame of a document given as `srcdoc` that the
 * test's page shows, by property name.
 */
const frameStyles: BrowserCommand<
  [properties: readonly string[], selector?: string]
> = async (context, properties, selector = ":root") =>
  (await shownFrame(context))
    .locator(selector)
    .first()
    .evaluate(
      (element, names) =>
        Object.fromEntries(
          names.map((name) => [
            name,
            getComputedStyle(element).getPropertyValue(name),
          ]),
        ),
      properties,
    );

/**
 * The width, in CSS pixels, of the vertical scroll bar of the frame of a
 * document given as `srcdoc` that the test's page shows: 0 without one.
 */
const frameScrollBarWidth: BrowserCommand = async (context) =>
  (await shownFrame(context)).evaluate(
    () => window.innerWidth - document.documentElement.clientWidth,
  );

/**
 * Clicks the first element that matches `selector` in the frame of a document
 * given as `srcdoc` that the test's page shows, as its own code may.
 */
const pressInFrame: BrowserCommand<[selector: string]> = async (
  context,
  selector,
) =>
  (await shownFrame(context)).locator(selector).first().dispatchEvent("click");

/** The commands, for the configuration of the project. */
export const FRAME_STYLE_COMMANDS = {
  frameStyles,
  frameScrollBarWidth,
  pressInFrame,
};

declare module "vitest/browser" {
  interface BrowserCommands {
    /** The computed styles of an element, or the root, of a frame of the test's page. */
    frameStyles: (
      properties: readonly string[],
      selector?: string,
    ) => Promise<Readonly<Record<string, string>>>;
    /** The width of the vertical scroll bar of a frame of the test's page. */
    frameScrollBarWidth: () => Promise<number>;
    /** Clicks an element of a frame of the test's page, inert or not. */
    pressInFrame: (selector: string) => Promise<void>;
  }
}
