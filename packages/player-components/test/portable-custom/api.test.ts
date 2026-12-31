/**
 * The portable custom interaction API across the frame's boundary, after
 * construction: the callbacks and the event the interaction sends, and the
 * methods of the instance the component calls, each of which the first
 * test module reports.
 */
import { nextEvent } from "@provatia/browser-testing/events";
import type { ItemKey, QtiValue, ResponseId } from "@provatia/kernel-client";
import {
  reportCount,
  reportsUntil,
} from "@provatia/player-testing/api-reports";
import { beforeAll, expect, onTestFinished, test, vi } from "vitest";
import { commands, page, userEvent } from "vitest/browser";

import {
  type ProvatiaItem,
  RenderingFailedEvent,
  ResponseChangedEvent,
  ResponseDelayedEvent,
  ResponseKeptEvent,
  SubmitItemEvent,
} from "../../src/index.ts";
import { PAUSE_MILLISECONDS } from "../../src/interactions/delayed-report.ts";
import { ENGLISH } from "../../src/locales/index.ts";
import { bodyRoot, directionOf } from "../placed-item.ts";
import { turnedOn } from "../supports.ts";
import { ASSETS_PATH } from "./origins.ts";
import {
  frameOf,
  itemMarkup,
  moduleUrl,
  placePortableItem,
  portableInteraction,
} from "./placed-interaction.ts";

/** The markup of an item without interactions, which replaces another. */
const NEXT_ITEM =
  '<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="next" title="Next" time-dependent="false"><qti-item-body><p>Next</p></qti-item-body></qti-assessment-item>';

/**
 * A module that registers the first test module's interaction type with
 * an interaction that runs `construction` once it has called onready, with
 * `dom`, `configuration`, and `instance` in scope, and whose response is
 * `response`, which the construction may set.
 */
function moduleConstructing(construction: string): string {
  return `define(["qtiCustomInteractionContext"], function (context) {
  context.register({
    typeIdentifier: "urn:fdc:provatia.com:2026:pci:api",
    getInstance: function (dom, configuration) {
      var response;
      var instance = {
        getResponse: function () { return response; },
      };
      configuration.onready(instance);
      ${construction}
      return instance;
    },
  });
});`;
}

/**
 * Places an item whose interaction runs `module`, served as a file of the
 * package named `name`.
 */
async function placeModule(
  name: string,
  module: string,
): Promise<ProvatiaItem> {
  const path = `${ASSETS_PATH}modules/${name}.js`;
  await commands.serveText(path, module);
  onTestFinished(() => commands.withdrawText(path));
  return placePortableItem(
    itemMarkup("api"),
    portableInteraction("api", {
      modules: { api: { primary: moduleUrl(path) } },
    }),
  );
}

/**
 * A module whose interaction's response changes, with a
 * `qti-interaction-changed` event, as its oncompleted runs.
 */
const CHANGING_ON_COMPLETION =
  moduleConstructing(`instance.oncompleted = function () {
        response = { base: { string: "Deimos" } };
        dom.dispatchEvent(new CustomEvent("qti-interaction-changed", {
          bubbles: true,
          detail: { interaction: instance },
        }));
      };`);

/** The component of the portable custom interaction `item` shows. */
function componentOf(
  item: ProvatiaItem,
): HTMLElementTagNameMap["provatia-portable-custom-interaction"] {
  const component = bodyRoot(item).querySelector(
    "provatia-portable-custom-interaction",
  );
  if (component === null) {
    throw new Error("the item renderer shows no portable custom interaction");
  }
  return component;
}

/** The frame of the portable custom interaction `item` shows, to act in. */
function frameContent(item: ProvatiaItem) {
  return page.frameLocator(page.elementLocator(frameOf(item)));
}

/** The message the portable custom interaction of `item` shows, if any. */
function alertOf(item: ProvatiaItem): Element | null | undefined {
  return componentOf(item).shadowRoot?.querySelector('[role="alert"]');
}

/** The text of the message {@link alertOf} finds, if any. */
function messageOf(item: ProvatiaItem): string | undefined {
  return alertOf(item)?.textContent.trim();
}

/**
 * The methods the first test module reports after its first `count`
 * reports, once it has reported `method`.
 */
async function methodsUntil(count: number, method: string): Promise<string[]> {
  return (await reportsUntil(count, method)).map((report) => report.method);
}

/**
 * Places an item whose interaction runs the first test module with the
 * properties `properties`, once the interaction is ready and its report of
 * getInstance has arrived, so that every later report is of a later call.
 */
async function placeReady(
  properties: Readonly<Record<string, string>> = {},
): Promise<ProvatiaItem> {
  const count = await reportCount();
  const item = placePortableItem(
    itemMarkup("api"),
    portableInteraction("api", { properties }),
  );
  await item.updateComplete;
  await reportsUntil(count, "getInstance");
  return item;
}

/**
 * The first test module's report of the call of setRenderingProperties
 * that `change` brings about.
 */
async function renderingAfter(change: () => void) {
  const count = await reportCount();
  change();
  return (await reportsUntil(count, "setRenderingProperties")).at(-1);
}

beforeAll(async () => {
  await commands.standIn();
  await commands.recordApiReports();
});

/**
 * player/portable-custom-interactions#Interaction constructed and responding
 */
test("each qti-interaction-changed is reported with what getResponse and getState return", async () => {
  const item = await placeReady();
  const count = await reportCount();
  const reported = nextEvent<ResponseChangedEvent>(
    item,
    ResponseChangedEvent.type,
  );
  await frameContent(item).getByLabelText("Answer").fill("Phobos");
  const event = await reported;
  expect(event.identifier).toBe("RESPONSE");
  expect(event.value).toEqual({ base: { string: "Phobos" } });
  expect(JSON.parse(event.state ?? "")).toMatchObject({ text: "Phobos" });
  expect(await methodsUntil(count, "getState")).toEqual([
    "getResponse",
    "getState",
  ]);
});

test("a change to no response is reported as NULL", async () => {
  const item = await placeReady();
  const field = frameContent(item).getByLabelText("Answer");
  const answered = nextEvent(item, ResponseChangedEvent.type);
  await field.fill("Phobos");
  await answered;
  const reported = nextEvent<ResponseChangedEvent>(
    item,
    ResponseChangedEvent.type,
  );
  await field.fill("");
  expect((await reported).value).toEqual({ base: null });
});

/**
 * player/portable-custom-interactions#Interaction reports its end
 */
test("ondone reports the response and state it is given, then asks the host to submit the item", async () => {
  const item = await placeReady();
  const frame = frameContent(item);
  await frame.getByLabelText("Answer").fill("42");
  const reported = nextEvent<ResponseChangedEvent>(
    item,
    ResponseChangedEvent.type,
  );
  const submitted = nextEvent<SubmitItemEvent>(item, SubmitItemEvent.type);
  await frame.getByRole("button", { name: "Done" }).click();
  const event = await reported;
  expect(event.value).toEqual({ base: { string: "42" } });
  expect(JSON.parse(event.state ?? "")).toMatchObject({ text: "42" });
  await submitted;
});

/** player/portable-custom-interactions#Item submitted */
test("a change of the item's status is passed to setRenderingProperties", async () => {
  const item = await placeReady();
  const count = await reportCount();
  item.status = "closed";
  const reports = await reportsUntil(count, "setRenderingProperties");
  expect(reports).toEqual([
    {
      method: "setRenderingProperties",
      properties: { pnp: { "access-for-all-pnp": {} }, status: "closed" },
    },
  ]);
});

test("while the item is read-only, the interaction is told it is closed, and its changes and ondone are not reported until it is told it is interacting again", async () => {
  const item = await placeReady();
  const events: string[] = [];
  item.addEventListener(ResponseChangedEvent.type, (event) => {
    events.push(JSON.stringify(event.value));
  });
  item.addEventListener(SubmitItemEvent.type, () => {
    events.push("submit");
  });
  expect(
    await renderingAfter(() => {
      item.readOnly = true;
    }),
  ).toMatchObject({ properties: { status: "closed" } });
  const frame = frameContent(item);
  await commands.writeInFrame("input", "Phobos");
  await commands.pressInFrame("button");
  expect(
    await renderingAfter(() => {
      item.readOnly = false;
    }),
  ).toMatchObject({ properties: { status: "interacting" } });
  // The frame's messages arrive in order, so this change comes after any
  // message of the changes before it.
  const reported = nextEvent(item, ResponseChangedEvent.type);
  await frame.getByLabelText("Answer").fill("Deimos");
  await reported;
  expect(events).toEqual([JSON.stringify({ base: { string: "Deimos" } })]);
});

test("a change told of before the item became read-only is reported, though ondone was called meanwhile", async () => {
  const item = await placeReady();
  const reported = nextEvent<ResponseChangedEvent>(
    item,
    ResponseChangedEvent.type,
  );
  const frame = frameContent(item);
  const told = nextEvent(item, ResponseDelayedEvent.type);
  await frame.getByLabelText("Answer").fill("Phobos");
  await told;
  await renderingAfter(() => {
    item.readOnly = true;
  });
  await commands.pressInFrame("button");
  expect((await reported).value).toEqual({ base: { string: "Phobos" } });
});

test("an interaction that calls its response invalid shows its custom validity message", async () => {
  const item = await placeReady({
    valid: "false",
    validityMessage: "Plot at least three points",
  });
  const count = await reportCount();
  expect(await item.reportValidity()).toBe(false);
  await item.updateComplete;
  expect(messageOf(item)).toBe("Plot at least three points");
  expect(alertOf(item)?.hasAttribute("lang")).toBe(false);
  expect(await methodsUntil(count, "getCustomValidity")).toEqual([
    "checkValidity",
    "getCustomValidity",
  ]);
});

test("an interaction that calls its response invalid with no message shows the locale's", async () => {
  const item = await placeReady({ valid: "false" });
  expect(await item.reportValidity()).toBe(false);
  await item.updateComplete;
  expect(messageOf(item)).toBe("This answer is not valid.");
  expect(alertOf(item)?.getAttribute("lang")).toBe("en");
});

/** player/design-system#English on a right-to-left page */
test("in a right-to-left question, the locale's message reads from left to right, and the content's own as the question does", async () => {
  for (const [validityMessage, message, direction] of [
    ["", "This answer is not valid.", "ltr"],
    ["Plot at least three points", "Plot at least three points", "rtl"],
  ] as const) {
    const item = await placeReady({ valid: "false", validityMessage });
    item.dir = "rtl";
    expect(await item.reportValidity()).toBe(false);
    await item.updateComplete;
    expect(directionOf(item, message)).toBe(direction);
  }
});

test("an interaction whose response is valid, or that cannot tell, shows no message", async () => {
  for (const properties of [{ valid: "true" }, {}]) {
    const item = await placeReady(properties);
    expect(await item.reportValidity()).toBe(true);
    await item.updateComplete;
    expect(messageOf(item)).toBeUndefined();
  }
});

/**
 * player/portable-custom-interactions#Interaction removed
 */
test("the interaction's oncompleted runs before the item renderer removes it", async () => {
  const item = await placeReady();
  const frame = componentOf(item).shadowRoot?.querySelector("iframe");
  const count = await reportCount();
  item.markup = NEXT_ITEM;
  await item.updateComplete;
  expect(frame?.isConnected).toBe(false);
  expect(await methodsUntil(count, "oncompleted")).toEqual([
    "getResponse",
    "getState",
    "oncompleted",
  ]);
});

/**
 * player/portable-custom-interactions#State changed without an event
 */
test("a state an interaction changed without telling is reported when the item renderer reads it", async () => {
  const item = await placeReady();
  await frameContent(item).getByLabelText("Note").fill("Mars");
  const reported = nextEvent<ResponseChangedEvent>(
    item,
    ResponseChangedEvent.type,
  );
  await item.readResponses();
  const event = await reported;
  expect(event.value).toBeUndefined();
  expect(JSON.parse(event.state ?? "")).toMatchObject({ note: "Mars" });
});

test("a state read before the interaction is removed is reported for the item that showed it", async () => {
  const item = await placeReady();
  item.itemKey = "MOON" as ItemKey;
  await frameContent(item).getByLabelText("Note").fill("Mars");
  const reported = nextEvent<ResponseChangedEvent>(
    item,
    ResponseChangedEvent.type,
  );
  item.itemKey = "NEXT" as ItemKey;
  item.markup = NEXT_ITEM;
  const event = await reported;
  expect(JSON.parse(event.state ?? "")).toMatchObject({ note: "Mars" });
  expect(event.item).toBe("MOON");
});

test("a change an interaction reports as it is removed names the item that showed it", async () => {
  const item = await placeModule(
    "changing-on-completion",
    CHANGING_ON_COMPLETION,
  );
  item.itemKey = "MOON" as ItemKey;
  await item.updateComplete;
  await componentOf(item).constructed;
  const reported = nextEvent<ResponseChangedEvent>(
    item,
    ResponseChangedEvent.type,
  );
  item.itemKey = "NEXT" as ItemKey;
  item.markup = NEXT_ITEM;
  const event = await reported;
  expect(event.value).toEqual({ base: { string: "Deimos" } });
  expect(event.item).toBe("MOON");
});

/** player/portable-custom-interactions#Default left as it is */
test.each([
  ["no response", {}],
  ["a default of the content", { RESPONSE: { base: { string: "Phobos" } } }],
])(
  "the state onready gives with %s is reported without a response",
  async (_, responses) => {
    const item = placePortableItem(
      itemMarkup("api"),
      portableInteraction("api"),
    );
    item.responses = responses;
    const event = await nextEvent<ResponseChangedEvent>(
      item,
      ResponseChangedEvent.type,
    );
    expect(event.value).toBeUndefined();
    expect(JSON.parse(event.state ?? "")).toMatchObject({ note: "" });
  },
);

/** player/portable-custom-interactions#Change told of as an interaction starts */
test("a change that an interaction without a response tells of as it starts is reported as no response, and as the change that does not come", async () => {
  const item = await placeModule(
    "changed-at-start",
    moduleConstructing(`instance.getState = function () { return "started"; };
      dom.dispatchEvent(new CustomEvent("qti-interaction-changed", {
        bubbles: true, detail: { interaction: instance },
      }));`),
  );
  const reported: unknown[] = [];
  item.addEventListener(ResponseChangedEvent.type, ({ value, state }) => {
    reported.push([value, state]);
  });
  await nextEvent(item, ResponseKeptEvent.type);
  expect(reported).toEqual([[undefined, "started"]]);
});

test("a change dispatched on the interaction's element without bubbling is reported", async () => {
  const reported = placeModule(
    "unbubbled",
    moduleConstructing(`response = { base: { string: "Phobos" } };
      dom.dispatchEvent(new CustomEvent("qti-interaction-changed", {
        detail: { interaction: instance },
      }));`),
  ).then((item) =>
    nextEvent<ResponseChangedEvent>(item, ResponseChangedEvent.type),
  );
  expect((await reported).value).toEqual({ base: { string: "Phobos" } });
});

test("an item no longer interacting takes no response and no submission from its interaction", async () => {
  const item = await placeReady();
  item.status = "closed";
  const events: Event[] = [];
  for (const type of [ResponseChangedEvent.type, SubmitItemEvent.type]) {
    item.addEventListener(type, (event) => {
      events.push(event);
    });
  }
  const count = await reportCount();
  await commands.writeInFrame("input", "Phobos");
  await reportsUntil(count, "getState");
  await commands.pressInFrame("button");
  // The frame answers in the order it is asked, after the change and the
  // ondone it sent first.
  await item.readResponses();
  expect(events).toEqual([]);
});

/** player/portable-custom-interactions#Pause while an answer is typed */
test("an interaction that closes as the candidate types in it takes no more of it, says what they answered, and takes their input once it is open again", async () => {
  const item = await placeReady();
  const field = frameContent(item).getByLabelText("Answer");
  let given: QtiValue | undefined;
  item.addEventListener(ResponseChangedEvent.type, ({ value }) => {
    given = value ?? given;
  });
  const type = async (key: string) => {
    await userEvent.keyboard(key);
    await item.readResponses();
  };
  await userEvent.click(field);
  await type("1");
  expect(given).toEqual({ base: { string: "1" } });
  const said = () =>
    componentOf(item)
      .shadowRoot?.querySelector('[role="status"]')
      ?.textContent.trim();
  expect(said()).toBe("");

  item.responses = { ["RESPONSE" as ResponseId]: given ?? { base: null } };
  item.status = "closed";
  await item.updateComplete;
  await type("2");
  expect(said()).toBe("Your answer: 1");
  // Nor once they press in the frame again.
  await commands.clickWhere("input");
  await type("2");
  await type("{Tab}2");

  item.status = "interacting";
  await item.updateComplete;
  expect(said()).toBe("");
  // It reports what its field holds, where that is no longer the answer.
  await item.readResponses();
  expect(given).toEqual({ base: { string: "1" } });
  await userEvent.click(field);
  await type("3");
  expect(given).toEqual({ base: { string: "13" } });
});

/** player/portable-custom-interactions#Pause right after the last key */
test("an interaction that closes right after a key reports it and tells of it at once", async () => {
  const item = await placeReady();
  const reported: unknown[] = [];
  item.addEventListener(ResponseChangedEvent.type, ({ value }) => {
    reported.push(value);
    item.responses = { ["RESPONSE" as ResponseId]: value ?? { base: null } };
  });
  const delayed = new Promise((resolve) => {
    item.addEventListener(ResponseDelayedEvent.type, resolve);
  });
  await userEvent.click(frameContent(item).getByLabelText("Answer"));
  await userEvent.keyboard("1");
  await delayed;
  expect(reported).toEqual([]);

  item.status = "closed";
  await item.updateComplete;
  const said = componentOf(item).shadowRoot?.querySelector('[role="status"]');
  expect(said?.textContent.trim()).toBe("Your answer: 1");
  await new Promise((resolve) => setTimeout(resolve, PAUSE_MILLISECONDS));
  expect(said?.isConnected).toBe(true);
  expect(said?.textContent.trim()).toBe("Your answer: 1");
  expect(reported).toEqual([{ base: { string: "1" } }]);
});

/** player/portable-custom-interactions#Closed interaction wider than a phone */
test("a closed interaction wider than its frame scrolls across, and hears of no key and no press on it", async () => {
  const before = await reportCount();
  const item = await placeModule(
    "wide",
    moduleConstructing(`dom.innerHTML = "<b>Wide</b>";
      dom.style.width = "3000px";
      ["keydown", "pointerdown", "click"].forEach(function (type) {
        (type === "keydown" ? document : dom).addEventListener(type, function () {
          console.info("api " + JSON.stringify({ method: type }));
        });
      });`),
  );
  await item.updateComplete;
  await componentOf(item).constructed;
  await commands.clickWhere("b");
  await userEvent.keyboard("a");
  const open = await methodsUntil(before, "keydown");
  expect(open).toEqual(expect.arrayContaining(["pointerdown", "click"]));

  item.status = "closed";
  await item.updateComplete;
  await commands.clickWhere("b");
  await userEvent.keyboard("a");
  expect(await commands.scrollFrameAcross()).toBeGreaterThan(0);
  expect(await reportCount()).toBe(before + open.length);
});

test.each([
  [{ base: null }, "No answer"],
  [undefined, "No answer"],
  [{ base: { boolean: false } }, "Your answer: false"],
  [{ list: { point: [[1, 2], "3 4"] } }, "Your answer: 1, 2, 3 4"],
  [
    { base: { file: { mime: "image/png", name: "graph.png", data: "AA==" } } },
    "Your answer: graph.png",
  ],
  [
    { base: { file: { mime: "image/png", data: "AA==" } } },
    "Your answer: image/png",
  ],
  [
    {
      record: [
        { name: "x", base: { integer: 0 } },
        { name: "y", base: null },
      ],
    },
    "Your answer: 0",
  ],
  // What the code of an interaction may give all the same.
  [{ base: { string: null } }, "No answer"],
  [{ record: 5 }, "Your answer: 5"],
])(
  "the answer %j of a closed interaction is told as %j",
  async (response, told) => {
    const item = await placeReady();
    item.responses = { ["RESPONSE" as ResponseId]: response as QtiValue };
    item.status = "closed";
    await item.updateComplete;
    await componentOf(item).updateComplete;
    expect(
      componentOf(item)
        .shadowRoot?.querySelector('[role="status"]')
        ?.textContent.trim(),
    ).toBe(told);
  },
);

/**
 * player/portable-custom-interactions#Interaction that does not answer
 */
test("an interaction whose frame does not answer the validity check within 1 second is taken as invalid, with the locale's message, and not twice in a row", async () => {
  // The interaction navigates its frame to another document, which holds
  // no bootstrap to answer, when it is told the item's status.
  const item = await placeModule(
    "navigating",
    moduleConstructing(`instance.setRenderingProperties = function () {
        location.replace("about:blank");
      };`),
  );
  await item.updateComplete;
  const component = componentOf(item);
  await component.constructed;
  const frame = component.shadowRoot?.querySelector("iframe");
  if (frame === null || frame === undefined) {
    throw new Error("the interaction shows no frame");
  }
  const navigated = nextEvent(frame, "load");
  item.status = "closed";
  await navigated;
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  onTestFinished(() => {
    vi.useRealTimers();
  });
  const validAfterASecond = () => {
    const isValid = item.reportValidity();
    vi.advanceTimersByTime(1000);
    expect(vi.getTimerCount()).toBe(0);
    return isValid;
  };
  expect(await validAfterASecond()).toBe(false);
  await item.updateComplete;
  expect(messageOf(item)).toBe(ENGLISH.strings.portableCustom.unanswered);
  expect(await validAfterASecond()).toBe(true);
});

test("an item that is left gives no answer that did not change while its interaction completes", async () => {
  const answered = (text: string) => ({
    ["RESPONSE" as ResponseId]: { base: { string: text } },
  });
  const item = await placeModule(
    "unchanged",
    moduleConstructing('response = { base: { string: "Io" } };'),
  );
  item.itemKey = "MOON" as ItemKey;
  item.responses = answered("Io");
  await item.updateComplete;
  await componentOf(item).constructed;
  const given: unknown[] = [];
  item.addEventListener(ResponseChangedEvent.type, ({ value }) => {
    given.push(value);
  });
  item.itemKey = "NEXT" as ItemKey;
  item.responses = answered("Mars");
  item.markup = NEXT_ITEM;
  await item.updateComplete;
  expect(given).toEqual([]);
});

/** player/portable-custom-interactions#Answer that cannot be read */
test("an answer that cannot be read takes the place of none, and the candidate and the host are told", async () => {
  for (const [name, broken] of [
    ["throwing", 'throw new Error("no answer");'],
    ["misshapen", 'return "Deimos";'],
    ["uncloneable", "return { base: { string: function () {} } };"],
  ] as const) {
    const item = await placeModule(
      name,
      moduleConstructing(`instance.getResponse = function () { ${broken} };`),
    );
    await item.updateComplete;
    await componentOf(item).constructed;
    const given: Event[] = [];
    const failures: string[] = [];
    item.addEventListener(ResponseChangedEvent.type, (event) => {
      given.push(event);
    });
    item.addEventListener(RenderingFailedEvent.type, (event) => {
      failures.push(event.error.name);
    });
    await item.readResponses();
    await componentOf(item).updateComplete;
    expect(given).toEqual([]);
    expect(failures).toEqual(["UnreadableResponseError"]);
    expect(
      componentOf(item).querySelector('[slot="messages"]')?.textContent,
    ).toBe(ENGLISH.strings.portableCustom.unreadable);
    expect(item.hasUnsaved).toBe(true);
    item.remove();
  }
});

test("the supports turned on apply to an item whose interaction never says that it is ready", async () => {
  const path = `${ASSETS_PATH}modules/never-ready.js`;
  await commands.serveText(
    path,
    moduleConstructing("").replace("configuration.onready(instance);", ""),
  );
  onTestFinished(() => commands.withdrawText(path));
  const item = placePortableItem(
    itemMarkup("api").replace(
      "<qti-item-body>",
      '<qti-item-body><p data-catalog-idref="moon">Moon</p>',
    ),
    portableInteraction("api", {
      modules: { api: { primary: moduleUrl(path) } },
    }),
  );
  item.catalogCards = [
    {
      document: { kind: "item" },
      catalog: "moon",
      card: '<qti-card xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" support="linguistic-guidance"><qti-html-content>A satellite</qti-html-content></qti-card>',
    },
  ];
  item.supports = turnedOn(
    ["magnification", "linguistic-guidance"],
    '<magnification><all-content zoom-amount="2"/></magnification>',
  );
  await expect.poll(() => getComputedStyle(item).zoom).toBe("2");
  await expect
    .poll(() =>
      bodyRoot(item).querySelector("[data-provatia-card]")?.checkVisibility(),
    )
    .toBe(true);
});

/** player/portable-custom-interactions#Interaction whose script fails */
test.each([
  ["throws as it loads", 'throw new Error("broken");'],
  ["is no script", "define(["],
  ["defines nothing", ""],
  [
    "throws as it is defined",
    'define([], function () { throw new Error("broken"); });',
  ],
  [
    "throws as it starts",
    moduleConstructing("").replace(
      "var response;",
      'throw new Error("broken");',
    ),
  ],
])(
  "an interaction whose script %s is said not to be shown, with a control that tries again",
  async (how, module) => {
    const item = await placeModule(how.replaceAll(" ", "-"), module);
    const shown = () => item.shadowRoot?.querySelector('[part="unloaded"]');
    await expect.poll(shown).not.toBeNull();
    expect(shown()?.textContent).toContain(ENGLISH.strings.item.unloaded);
    expect(shown()?.querySelector("button")).not.toBeNull();
    // Nothing holds the candidate at the item.
    await item.readResponses();
    expect(await item.reportValidity()).toBe(true);
  },
);

/** A module whose interaction has a button that gives an answer. */
const ANSWERING = moduleConstructing(`dom.changed = function () {
        response = { base: { string: "Deimos" } };
        dom.dispatchEvent(new CustomEvent("qti-interaction-changed", {
          detail: { interaction: instance },
        }));
      };
      var button = document.createElement("button");
      button.textContent = "Answer";
      button.onclick = dom.changed;
      dom.append(button);`);

/** The answer given at the button of the interaction `item` shows. */
async function answerGiven(item: ProvatiaItem): Promise<unknown> {
  const given = nextEvent<ResponseChangedEvent>(
    item,
    ResponseChangedEvent.type,
  );
  await frameContent(item).getByRole("button", { name: "Answer" }).click();
  return (await given).value;
}

/** player/portable-custom-interactions#Interaction whose script fails */
test("an interaction whose script failed is constructed in its place once the candidate tries again", async () => {
  const item = await placeModule("mended", 'throw new Error("broken");');
  const component = componentOf(item);
  const retry = () =>
    item.shadowRoot?.querySelector<HTMLElement>('[part="unloaded"] button');
  await expect.poll(retry).not.toBeNull();
  await commands.serveText(`${ASSETS_PATH}modules/mended.js`, ANSWERING);
  await userEvent.click(retry() ?? item);
  await item.updateComplete;
  expect(retry()).toBeNull();
  expect(componentOf(item)).toBe(component);
  expect(await answerGiven(item)).toEqual({ base: { string: "Deimos" } });
});

/** A module whose interaction never calls onready. */
const NEVER_READY = ANSWERING.replace("configuration.onready(instance);", "");

/** player/portable-custom-interactions#Interaction that never starts */
test("an interaction that does not say that it is ready is told of after 30 seconds and the waits of its modules, until it gives an answer", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  onTestFinished(() => {
    vi.useRealTimers();
  });
  const item = await placeModule("never-ready", NEVER_READY);
  const failures: string[] = [];
  item.addEventListener(RenderingFailedEvent.type, (event) => {
    failures.push(event.error.name);
  });
  // Its frame has loaded, and it is waited for.
  await expect.poll(() => vi.getTimerCount()).toBe(1);
  vi.advanceTimersByTime(36_900);
  expect(failures).toEqual([]);
  vi.advanceTimersByTime(200);
  expect(failures).toEqual(["InteractionConstructionError"]);
  await componentOf(item).updateComplete;
  expect(messageOf(item)).toBe(ENGLISH.strings.portableCustom.silent);
  vi.useRealTimers();
  expect(await answerGiven(item)).toEqual({ base: { string: "Deimos" } });
  await componentOf(item).updateComplete;
  expect(messageOf(item)).toBeUndefined();
});

/** player/portable-custom-interactions#Change at each key */
test("the changes an interaction tells of at each key are given once for a pause, and at once as the responses are read", async () => {
  const item = await placeModule(
    "changing-often",
    moduleConstructing(`for (var key = 1; key <= 50; key += 1) {
        response = { base: { string: "Iron".repeat(key) } };
        dom.dispatchEvent(new CustomEvent("qti-interaction-changed", {
          detail: { interaction: instance },
        }));
      }`),
  );
  const given: unknown[] = [];
  item.addEventListener(ResponseChangedEvent.type, ({ value }) => {
    given.push(value);
  });
  await item.updateComplete;
  await componentOf(item).constructed;
  await item.readResponses();
  expect(given).toEqual([{ base: { string: "Iron".repeat(50) } }]);
});
