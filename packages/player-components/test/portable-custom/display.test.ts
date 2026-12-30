/**
 * How the item renderer shows a portable custom interaction: its frame
 * sized to its content, and the interaction constructed again, with the
 * state it last reported, when its markup changes.
 */
import type { ResponseId } from "@provatia/kernel-client";
import {
  type Report,
  reportCount,
  reportsUntil,
} from "@provatia/player-testing/api-reports";
import { beforeAll, expect, onTestFinished, test, vi } from "vitest";
import { commands, page } from "vitest/browser";

import "../../src/index.ts";
import { ENGLISH } from "../../src/locales/index.ts";
import { bodyRoot } from "../placed-item.ts";
import { turnedOn } from "../supports.ts";
import { ASSETS_PATH, OTHER_ASSET_PATH } from "./origins.ts";
import {
  frameOf,
  itemMarkup,
  moduleUrl,
  placePortableItem,
  portableInteraction,
} from "./placed-interaction.ts";

beforeAll(async () => {
  await commands.standIn();
  await commands.recordApiReports();
});

/** player/accessibility#Portable custom interaction not masked */
test("answer masking leaves a portable custom interaction shown, with nothing to reveal", async () => {
  const item = placePortableItem(
    itemMarkup("api"),
    portableInteraction("api", { properties: { height: "120" } }),
  );
  item.supports = turnedOn(["answer-masking"]);
  await item.updateComplete;
  await expect.poll(() => frameOf(item).checkVisibility()).toBe(true);
  const component = bodyRoot(item).querySelector(
    "provatia-portable-custom-interaction",
  );
  if (!component?.shadowRoot) {
    throw new Error("the item shows no portable custom interaction");
  }
  expect(component.shadowRoot.querySelector("[data-reveal]")).toBeNull();
});

/** The height at which `item` shows its portable custom interaction. */
function shownHeight(item: HTMLElement): number {
  const { host } = frameOf(item).getRootNode() as ShadowRoot;
  return host.getBoundingClientRect().height;
}

/** player/portable-custom-interactions#Magnified interaction */
test("magnification of all content by 2 shows a portable custom interaction at twice its size", async () => {
  const item = placePortableItem(
    itemMarkup("api"),
    portableInteraction("api", { properties: { height: "120" } }),
  );
  item.supports = turnedOn(
    ["magnification"],
    '<magnification><all-content zoom-amount="2"/></magnification>',
  );
  await item.updateComplete;
  await expect.poll(() => shownHeight(item)).toBe(240);
});

/** player/portable-custom-interactions#Theme and text appearance inside the frame */
test("the frame's document takes the dark variant's token values and the font size of the candidate's text appearance", async () => {
  const dark = document.createElement("div");
  dark.setAttribute("data-provatia-variant", "dark");
  const probe = document.createElement("p");
  dark.append(probe);
  document.body.append(dark);
  onTestFinished(() => dark.remove());
  const item = placePortableItem(
    itemMarkup("api"),
    portableInteraction("api", { properties: { height: "120" } }),
  );
  dark.append(item);
  item.supports = turnedOn(
    ["text-appearance"],
    "<text-appearance><font-size>18</font-size></text-appearance>",
  );
  await item.updateComplete;
  const surface = "--provatia-semantic-color-surface-default";
  const probed = getComputedStyle(probe);
  probe.style.background = `var(${surface})`;
  const expected = {
    [surface]: probed.getPropertyValue(surface),
    "background-color": probed.backgroundColor,
    "font-size": `${String(Number.parseFloat(probed.fontSize) * 1.5)}px`,
  };
  await expect
    .poll(() => commands.frameStyles(Object.keys(expected)))
    .toEqual(expected);
});

test("the frame's document takes the token values of the variant a host names once the interaction runs", async () => {
  const host = document.createElement("div");
  host.setAttribute("data-provatia-variant", "light");
  const probe = document.createElement("p");
  host.append(probe);
  document.body.append(host);
  onTestFinished(() => host.remove());
  const item = placePortableItem(
    itemMarkup("api"),
    portableInteraction("api", { properties: { height: "120" } }),
  );
  host.append(item);
  await item.updateComplete;
  const surface = "--provatia-semantic-color-surface-default";
  const surfaceOf = () => getComputedStyle(probe).getPropertyValue(surface);
  const light = surfaceOf();
  await expect
    .poll(() => commands.frameStyles([surface]))
    .toEqual({ [surface]: light });
  host.setAttribute("data-provatia-variant", "dark");
  const dark = surfaceOf();
  expect(dark).not.toBe(light);
  await expect
    .poll(() => commands.frameStyles([surface]))
    .toEqual({ [surface]: dark });
});

/** player/accessibility#Portable custom interaction not read */
test("read-aloud speaks nothing from inside a portable custom interaction", async () => {
  const spoken: string[] = [];
  const speaking = vi
    .spyOn(speechSynthesis, "speak")
    .mockImplementation((utterance) => {
      spoken.push(utterance.text);
      queueMicrotask(() => {
        utterance.dispatchEvent(new Event("end"));
      });
    });
  onTestFinished(() => speaking.mockRestore());
  const item = placePortableItem(
    itemMarkup("api", "", "<p>Drag each moon to its orbit.</p>").replace(
      "<qti-item-body>",
      "<qti-item-body><p>Plot the moons of Mars.</p>",
    ),
    portableInteraction("api"),
  );
  item.supports = turnedOn(
    ["spoken"],
    "<spoken><reading-type>computer-read-aloud</reading-type><link-indication>none</link-indication><typing-echo>none</typing-echo></spoken>",
  );
  await item.updateComplete;
  const control = item.shadowRoot?.querySelector<HTMLElement>(
    '[part="read-aloud"]',
  );
  control?.click();
  await expect.poll(() => spoken).toEqual(["Plot the moons of Mars."]);
  await expect
    .poll(() => control?.textContent.trim())
    .toBe(ENGLISH.strings.readAloud.start);
  expect(spoken).toEqual(["Plot the moons of Mars."]);
});

/**
 * player/portable-custom-interactions#Sized to its content
 */
test("an interaction whose content is 480 CSS pixels high is shown 480 CSS pixels high, without a scroll bar of its own", async () => {
  const item = placePortableItem(
    itemMarkup("api"),
    portableInteraction("api", { properties: { height: "480" } }),
  );
  await item.updateComplete;
  await expect.poll(() => shownHeight(item)).toBe(480);
  expect(await commands.frameScrollBarWidth()).toBe(0);
});

/**
 * player/portable-custom-interactions#Content sized by the viewport
 *
 * The last grows once the frame has taken its height.
 */
test.each([
  ["80vh", "0", "80vh"],
  ["100vh", "16px", "calc(100vh + 32px)"],
  ["1200px", "0", "1200px"],
  ["1200px", "0", "1300px", "1300px"],
])(
  "content %s high with a padding of %s is shown %s high, and stays so",
  async (height, padding, shown, later = height) => {
    const path = `${ASSETS_PATH}modules/sized.js`;
    onTestFinished(() => commands.withdrawText(path));
    await commands.serveText(
      path,
      `define(["qtiCustomInteractionContext"], function (context) {
  context.register({
    typeIdentifier: "urn:fdc:provatia.com:2026:pci:api",
    getInstance: function (dom, configuration) {
      dom.style.minHeight = "${height}";
      dom.style.padding = "${padding}";
      setTimeout(function () { dom.style.minHeight = "${later}"; }, 300);
      configuration.onready({});
    },
  });
});`,
    );
    const probe = document.createElement("div");
    probe.style.height = shown;
    document.body.append(probe);
    const expected = Math.ceil(probe.getBoundingClientRect().height);
    // Chromium draws no frame that it would have beneath the viewport.
    probe.remove();
    const item = placePortableItem(
      itemMarkup("api"),
      portableInteraction("api", {
        modules: { api: { primary: moduleUrl(path) } },
      }),
    );
    await expect.poll(() => shownHeight(item)).toBe(expected);
    // Reports that brought about each other would come at each frame.
    await new Promise((resolve) => setTimeout(resolve, 500));
    expect(shownHeight(item)).toBe(expected);
  },
);

test("an interaction whose markup changes is constructed again with the new markup and the state it last reported", async () => {
  const identifier = "RESPONSE" as ResponseId;
  const before = await reportCount();
  const item = placePortableItem(
    itemMarkup("api", "", "<p>Score: 0</p>"),
    portableInteraction("api"),
  );
  item.states = { [identifier]: '{"text":"Phobos"}' };
  await item.updateComplete;
  // The report of the first construction reaches the test after the
  // update, and is waited for before the reports of the second are
  // counted.
  await reportsUntil(before, "getInstance");
  const count = await reportCount();
  item.markup = itemMarkup("api", "", "<p>Score: 1</p>");
  item.states = { [identifier]: '{"text":"Deimos"}' };
  await item.updateComplete;
  const reports = await reportsUntil(count, "getInstance");
  expect(reports.map((report: Report) => report.method)).toEqual([
    "getResponse",
    "getState",
    "oncompleted",
    "getInstance",
  ]);
  expect(reports.at(-1)?.received).toMatchObject({
    markup: "<p>Score: 1</p>",
    state: '{"text":"Deimos"}',
  });
});

test("content wider than the frame scrolls across, and the frame has no vertical scroll bar", async () => {
  const path = `${ASSETS_PATH}modules/overflow.js`;
  onTestFinished(() => commands.withdrawText(path));
  await commands.serveText(
    path,
    `define(["qtiCustomInteractionContext"], function (context) {
  context.register({
    typeIdentifier: "urn:fdc:provatia.com:2026:pci:api",
    getInstance: function (dom, configuration) {
      var style = getComputedStyle(document.documentElement);
      console.info("api " + JSON.stringify({
        method: "overflow",
        properties: { x: style.overflowX, y: style.overflowY },
      }));
      configuration.onready({});
    },
  });
});`,
  );
  const count = await reportCount();
  placePortableItem(
    itemMarkup("api"),
    portableInteraction("api", {
      modules: { api: { primary: moduleUrl(path) } },
    }),
  );
  const reports = await reportsUntil(count, "overflow");
  expect(reports.at(-1)?.properties).toEqual({ x: "auto", y: "hidden" });
});

test("an interaction moved in the page is constructed again with the state it last reported", async () => {
  const before = await reportCount();
  const item = placePortableItem(itemMarkup("api"), portableInteraction("api"));
  await item.updateComplete;
  await reportsUntil(before, "getInstance");
  const frame = page.frameLocator(page.elementLocator(frameOf(item)));
  await frame.getByLabelText("Answer").fill("Phobos");
  await reportsUntil(before, "getState");
  const count = await reportCount();
  const holder = document.createElement("div");
  document.body.append(holder);
  onTestFinished(() => holder.remove());
  holder.append(item);
  const state = (await reportsUntil(count, "getInstance")).findLast(
    (report: Report) => report.method === "getInstance",
  )?.received?.["state"];
  expect(JSON.parse(String(state))).toMatchObject({ text: "Phobos" });
});

/** player/portable-custom-interactions#Fonts of the languages in an interaction */
test("a portable custom interaction is set in the font of its item's language, and a paragraph in it in that of its own", async () => {
  const item = placePortableItem(
    itemMarkup("api", "", '<p xml:lang="ja">火星</p>').replace(
      " title=",
      ' xml:lang="ar" title=',
    ),
    portableInteraction("api"),
  );
  await item.updateComplete;
  const probe = document.createElement("p");
  document.body.append(probe);
  onTestFinished(() => probe.remove());
  const computed = (font: string, height: string) => {
    probe.style.fontFamily = `var(--provatia-semantic-font-family-${font})`;
    probe.style.lineHeight = `var(--provatia-semantic-font-line-height-${height})`;
    const { fontFamily, lineHeight } = getComputedStyle(probe);
    return { "font-family": fontFamily, "line-height": lineHeight };
  };
  const names = ["font-family", "line-height"];
  await expect
    .poll(() => commands.frameStyles(names))
    .toEqual(computed("arabic", "arabic"));
  expect(await commands.frameStyles(names, "p")).toEqual(
    computed("japanese", "arabic"),
  );
});

/** player/portable-custom-interactions#Stylesheet of the interaction */
test("a stylesheet a portable custom interaction declares styles its document, and nothing of the item around it", async () => {
  const path = `${OTHER_ASSET_PATH}styles/chart.css`;
  await commands.serveText(path, "html, p { text-indent: 3px; }");
  onTestFinished(() => commands.withdrawText(path));
  const item = placePortableItem(
    itemMarkup("api")
      .replace("<qti-item-body>", "<qti-item-body><p>Plot the moons.</p>")
      .replace(
        "</qti-interaction-markup>",
        `</qti-interaction-markup><qti-stylesheet href="${path}" type="text/css"/>`,
      ),
    portableInteraction("api"),
  );
  await item.updateComplete;
  await expect
    .poll(() => commands.frameStyles(["text-indent"]))
    .toEqual({ "text-indent": "3px" });
  const around = bodyRoot(item).querySelector("p");
  expect(around && getComputedStyle(around).textIndent).toBe("0px");
});
