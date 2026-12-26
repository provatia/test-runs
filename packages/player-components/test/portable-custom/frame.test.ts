/**
 * The frame a portable custom interaction runs in: its sandbox, its content
 * security policy, and the loading of its modules by RequireJS from their
 * primary and fallback locations.
 */
import { beforeAll, expect, onTestFinished, test } from "vitest";
import { commands } from "vitest/browser";

import { FRAME_SCRIPT_HASHES } from "../../src/interactions/portable-custom/frame-script-hashes.ts";
import "../../src/index.ts";
import {
  ASSETS_PATH,
  assetUrl,
  KERNEL_ORIGIN,
  UNANSWERED_PATH,
} from "./origins.ts";
import {
  frameOf,
  itemMarkup,
  moduleUrl,
  placePortableItem,
  portableInteraction,
} from "./placed-interaction.ts";

beforeAll(async () => {
  await commands.standIn();
});

/** The document given to the frame that `item` shows its interaction in. */
function documentOf(item: HTMLElement): Document {
  return new DOMParser().parseFromString(frameOf(item).srcdoc, "text/html");
}

test("the frame allows scripts alone, and its policy limits what it loads to the delivery's assets", async () => {
  const item = placePortableItem(itemMarkup("api"), portableInteraction("api"));
  await item.updateComplete;
  expect(frameOf(item).getAttribute("sandbox")).toBe("allow-scripts");
  const policy = documentOf(item)
    .querySelector('meta[http-equiv="Content-Security-Policy"]')
    ?.getAttribute("content");
  const prefix = new URL(assetUrl("")).href.replace(/[^/]+\/$/, "");
  expect(policy?.split("; ")).toEqual([
    "default-src 'none'",
    `script-src ${FRAME_SCRIPT_HASHES.join(" ")} ${prefix}`,
    `style-src 'unsafe-inline' ${prefix}`,
    `img-src ${prefix} data: blob:`,
    `media-src ${prefix} data: blob:`,
    `font-src ${prefix} data:`,
    `connect-src ${prefix}`,
  ]);
});

/** player/portable-custom-interactions#Language that the item alone states */
test.each([
  ["the item alone states", 'xml:lang="ar"', "", "ar"],
  ["the body states, over the item's", 'xml:lang="id"', 'xml:lang="ar"', "ar"],
  ["the page states, where the item states none", "", "", "en"],
])(
  "the frame's document is in the language that %s, and runs as the body does",
  async (_, ofItem, ofBody, language) => {
    const item = placePortableItem(
      itemMarkup("api")
        .replace(" title=", ` ${ofItem} title=`)
        .replace("<qti-item-body", `<qti-item-body dir="rtl" ${ofBody}`),
      portableInteraction("api"),
    );
    await item.updateComplete;
    const { lang, dir } = documentOf(item).documentElement;
    expect({ lang, dir }).toEqual({ lang: language, dir: "rtl" });
  },
);

test("the first module loads from its primary location", async () => {
  const before = (await commands.recordedRequests()).length;
  const item = placePortableItem(itemMarkup("api"), portableInteraction("api"));
  await item.updateComplete;
  expect((await commands.recordedRequests()).slice(before)).toEqual([
    assetUrl("modules/api.js"),
  ]);
});

/**
 * player/portable-custom-interactions#Primary module location timing out
 */
test("a module whose primary location, given 2 seconds, sends nothing for 2 seconds loads from its fallback location", async () => {
  const before = (await commands.recordedRequests()).length;
  const started = performance.now();
  const item = placePortableItem(
    itemMarkup("api"),
    portableInteraction("api", {
      modules: {
        api: {
          primary: moduleUrl(`${UNANSWERED_PATH}api.js`, 2),
          fallback: moduleUrl(new URL(assetUrl("modules/api.js")).pathname),
        },
      },
    }),
  );
  await item.updateComplete;
  const waited = performance.now() - started;
  expect((await commands.recordedRequests()).slice(before)).toEqual([
    `${KERNEL_ORIGIN}${UNANSWERED_PATH}api.js`,
    assetUrl("modules/api.js"),
  ]);
  // The fallback waits 7 seconds, which the primary location did not.
  expect(waited).toBeGreaterThanOrEqual(2000);
  expect(waited).toBeLessThan(7000);
});

test("each location is given up after its own wait, though a later location is given 0 seconds", async () => {
  const helper = `${ASSETS_PATH}modules/helper.js`;
  await commands.serveText(helper, "define([], function () { return {}; });");
  onTestFinished(() => commands.withdrawText(helper));
  // Without its `module`, the interaction loads every module it declares,
  // in order.
  const markup = itemMarkup("api").replace(' module="api"', "");
  const before = (await commands.recordedRequests()).length;
  const started = performance.now();
  const item = placePortableItem(
    markup,
    portableInteraction("api", {
      modules: {
        api: {
          primary: moduleUrl(`${UNANSWERED_PATH}api.js`, 2),
          fallback: moduleUrl(new URL(assetUrl("modules/api.js")).pathname),
        },
        helper: { primary: moduleUrl(helper, 0) },
      },
    }),
  );
  await item.updateComplete;
  const waited = performance.now() - started;
  expect((await commands.recordedRequests()).slice(before)).toEqual([
    `${KERNEL_ORIGIN}${UNANSWERED_PATH}api.js`,
    `${KERNEL_ORIGIN}${helper}`,
    assetUrl("modules/api.js"),
  ]);
  expect(waited).toBeGreaterThanOrEqual(2000);
  expect(waited).toBeLessThan(7000);
});
