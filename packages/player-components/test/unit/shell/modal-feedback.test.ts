import { nextEvent } from "@provatia/browser-testing/events";
import { pressEnterAt } from "@provatia/browser-testing/keys";
import { DOUBLE_CLICK_MILLISECONDS } from "@provatia/tokens/presses";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import {
  InvalidItemMarkupError,
  type ProvatiaModalFeedback,
  RenderingFailedEvent,
} from "../../../src/index.ts";
import "../../../src/shell/later-components.ts";
import { INDONESIAN, INDONESIAN_LATER } from "../../../src/locales/index.ts";
import { accessibleNodes } from "../../accessibility-tree.ts";
import { bodyRoot, partOf, placeInPage, placeItem } from "../../placed-item.ts";
import { turnedOn } from "../../supports.ts";
import { resizeViewport } from "../../viewport.ts";

/** The markup of an item whose modal feedback holds the paragraph `text`. */
function withFeedback(text: string, head = ""): string {
  return itemMarkup(
    "<p>Which planet is nearest the Sun?</p>",
    head,
    `<qti-modal-feedback outcome-identifier="FEEDBACK" show-hide="show" identifier="nearest"><qti-content-body><p>${text}</p></qti-content-body></qti-modal-feedback>`,
  );
}

/** The modal feedback of `markup`, placed in the page and rendered. */
async function placeModalFeedback(
  markup: string,
): Promise<ProvatiaModalFeedback> {
  const feedback = document.createElement("provatia-modal-feedback");
  feedback.base = "https://kernel.example";
  feedback.markup = markup;
  placeInPage(feedback);
  await feedback.updateComplete;
  return feedback;
}

/** The dialog `feedback` shows, if any. */
function dialogOf(
  feedback: ProvatiaModalFeedback,
): HTMLDialogElement | null | undefined {
  return feedback.shadowRoot?.querySelector<HTMLDialogElement>(
    '[part="feedback"]',
  );
}

/**
 * The shadow root of the first modal feedback `feedback` shows, if any, which
 * holds it with its stylesheets.
 */
function sectionOf(
  feedback: ProvatiaModalFeedback,
): ShadowRoot | null | undefined {
  return dialogOf(feedback)?.querySelector(".sections > *")?.shadowRoot;
}

test("the dialog opens once for each markup, and again for other markup with modal feedback", async () => {
  const markup = withFeedback("Mercury orbits nearest the Sun");
  const feedback = await placeModalFeedback(markup);
  const dialog = dialogOf(feedback);
  expect(dialog?.open).toBe(true);
  dialog?.querySelector<HTMLButtonElement>('[part="feedback-close"]')?.click();
  feedback.locale = INDONESIAN;
  await feedback.updateComplete;
  expect(dialogOf(feedback)?.open).toBe(false);
  feedback.markup = withFeedback("Venus comes second");
  await feedback.updateComplete;
  expect(dialogOf(feedback)?.open).toBe(true);
  expect(sectionOf(feedback)?.textContent).toContain("Venus comes second");
});

test("the dialog is as wide as its feedback once a question before it had columns", async () => {
  await resizeViewport(1280, 696);
  const markup = withFeedback(
    "Mercury is the nearest, at about 58 million kilometres. Venus comes second.",
  );
  const widthOf = async () => {
    const feedback = await placeModalFeedback(markup);
    const width = dialogOf(feedback)?.getBoundingClientRect().width;
    feedback.remove();
    return width;
  };
  const width = await widthOf();
  expect(width).toBeGreaterThan(400);
  const item = placeItem(
    itemMarkup(
      '<div class="qti-layout-row"><div class="qti-layout-col6">Mercury</div></div>',
    ),
  );
  await item.updateComplete;
  await expect
    .poll(() => {
      const column = bodyRoot(item).querySelector(".qti-layout-col6");
      return column && getComputedStyle(column).float;
    })
    .toBe("left");
  expect(await widthOf()).toBe(width);
});

test("a new list of the same catalog cards leaves the feedback shown", async () => {
  const feedback = await placeModalFeedback(
    withFeedback("Mercury orbits nearest the Sun"),
  );
  const paragraph = sectionOf(feedback)?.querySelector("p");
  expect(paragraph?.textContent).toBe("Mercury orbits nearest the Sun");
  feedback.catalogCards = [];
  await feedback.updateComplete;
  expect(sectionOf(feedback)?.querySelector("p")).toBe(paragraph);
});

test("the dialog takes its text from the locale, marked with its language", async () => {
  const feedback = document.createElement("provatia-modal-feedback");
  feedback.locale = INDONESIAN;
  feedback.base = "https://kernel.example";
  feedback.markup = withFeedback("Periksa satuan jawabanmu");
  placeInPage(feedback);
  await feedback.updateComplete;
  const close = dialogOf(feedback)?.querySelector('[part="feedback-close"]');
  expect(close?.textContent.trim()).toBe(INDONESIAN_LATER.feedback.close);
  expect(close?.getAttribute("lang")).toBe(INDONESIAN.language);
});

test("the item's stylesheets style its modal feedback, and those it declares come after them", async () => {
  const feedback = await placeModalFeedback(
    withFeedback(
      "Mercury",
      '<qti-stylesheet href="/v1/assets/grant/root/item.css" type="text/css"/>',
    ).replace(
      "<qti-content-body>",
      '<qti-stylesheet href="/v1/assets/grant/root/hint.css" type="text/css"/><qti-content-body>',
    ),
  );
  expect(
    [...(sectionOf(feedback)?.querySelectorAll("link") ?? [])].map(
      (link) => link.href,
    ),
  ).toEqual([
    "https://kernel.example/v1/assets/grant/root/item.css",
    "https://kernel.example/v1/assets/grant/root/hint.css",
  ]);
});

test("an item without modal feedback shows no dialog", async () => {
  const feedback = await placeModalFeedback(itemMarkup("<p>Mars</p>"));
  expect(dialogOf(feedback)).toBeNull();
});

test("markup the dialog cannot show is reported with a RenderingFailedEvent, and nothing is shown", async () => {
  const feedback = document.createElement("provatia-modal-feedback");
  feedback.base = "https://kernel.example";
  feedback.markup = "<qti-assessment-item";
  const reported = nextEvent<RenderingFailedEvent>(
    feedback,
    RenderingFailedEvent.type,
  );
  placeInPage(feedback);
  expect((await reported).error).toBeInstanceOf(InvalidItemMarkupError);
  expect(dialogOf(feedback)).toBeNull();
});

/**
 * player/accessibility#Catalog support in modal feedback
 */
test("the modal feedback presents the item's cards of its catalogs that the supports turn on, and the presentation of content they ask for", async () => {
  const feedback = document.createElement("provatia-modal-feedback");
  feedback.base = "https://kernel.example";
  feedback.markup = itemMarkup(
    "<p>Which planet is nearest the Sun?</p>",
    "",
    '<qti-modal-feedback outcome-identifier="FEEDBACK" show-hide="show" identifier="nearest" title="Nearest planet"><qti-content-body><p><span data-catalog-idref="orbit">Mercury</span> orbits nearest the Sun.</p></qti-content-body></qti-modal-feedback>',
  );
  feedback.catalogCards = [
    {
      document: { kind: "item" },
      catalog: "orbit",
      card: '<qti-card xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" support="linguistic-guidance"><qti-html-content>An orbit is the path around a star.</qti-html-content></qti-card>',
    },
  ];
  feedback.supports = turnedOn(
    ["linguistic-guidance", "text-appearance"],
    "<text-appearance><uniform-font-sizing/></text-appearance>",
  );
  placeInPage(feedback);
  await feedback.updateComplete;
  const root = sectionOf(feedback);
  const presented = root?.querySelector("[data-provatia-card]");
  expect(presented?.textContent.trim()).toBe(
    "An orbit is the path around a star.",
  );
  expect(presented?.checkVisibility()).toBe(true);
  const heading = root?.querySelector("h2");
  const section = heading?.parentElement;
  if (!heading || !section) {
    throw new Error("the modal feedback shows no titled section");
  }
  expect(getComputedStyle(heading).fontSize).toBe(
    getComputedStyle(section).fontSize,
  );
});

/** player/accessibility#Text appearance of components and modal feedback */
test("the dialog takes the font size and the colours of the text appearance", async () => {
  const feedback = document.createElement("provatia-modal-feedback");
  feedback.base = "https://kernel.example";
  feedback.markup = withFeedback("Mercury orbits nearest the Sun");
  feedback.supports = turnedOn(
    ["text-appearance"],
    "<text-appearance><font-size>18</font-size><font-color>#FFFF00</font-color><background-color>#000000</background-color></text-appearance>",
  );
  placeInPage(feedback);
  await feedback.updateComplete;
  const dialog = dialogOf(feedback);
  if (!dialog) {
    throw new Error("the modal feedback shows no dialog");
  }
  const style = getComputedStyle(dialog);
  expect(style.fontSize).toBe("24px");
  expect(style.color).toBe("rgb(255, 255, 0)");
  expect(style.backgroundColor).toBe("rgb(0, 0, 0)");
});

/** player/accessibility#Magnification */
test("the modal feedback of a magnified item renderer is magnified once", async () => {
  const item = placeItem(withFeedback("Mercury orbits nearest the Sun"));
  item.supports = turnedOn(
    ["magnification"],
    '<magnification><all-content zoom-amount="2"/></magnification>',
  );
  await item.updateComplete;
  const feedback = item.shadowRoot?.querySelector("provatia-modal-feedback");
  if (!feedback) {
    throw new Error("the item renderer shows no modal feedback");
  }
  await feedback.updateComplete;
  expect(getComputedStyle(item).zoom).toBe("2");
  expect(getComputedStyle(feedback).zoom).toBe("1");
});

test("modal feedback the candidate closed stays closed as its item is given again with renewed asset URLs", async () => {
  const markup = (grant: string) =>
    itemMarkup(
      "",
      "",
      `<qti-modal-feedback outcome-identifier="FEEDBACK" identifier="ok" show-hide="show"><qti-content-body><img src="/v1/assets/${grant}/rot_1/mars.png" alt="Mars"/></qti-content-body></qti-modal-feedback>`,
    );
  const element = document.createElement("provatia-modal-feedback");
  element.base = "https://kernel.example";
  element.markup = markup("grant-1");
  placeInPage(element);
  await element.updateComplete;
  const dialog = partOf(element, '[part="feedback"]', "dialog");
  partOf(element, '[part="feedback-close"]', "control that closes it").click();
  element.markup = markup("grant-2");
  await element.updateComplete;
  expect(dialog.isConnected).toBe(true);
  expect(dialog.hasAttribute("open")).toBe(false);
});

/** player/shell#Hint in a dialog */
test("the focus has left the feedback as it tells that it is closed", async () => {
  const feedback = await placeModalFeedback(withFeedback("Look closer"));
  const focused = new Promise((told) => {
    feedback.addEventListener("close", () => told(document.activeElement));
  });
  partOf(feedback, '[part="feedback-close"]', "control that closes it").focus();
  await userEvent.keyboard("{Enter}");
  expect(await focused).toBe(document.body);
});

/** player/rendering#The same feedback again */
test("the same modal feedback opens again once the candidate has submitted again, and is not opened by anything else", async () => {
  const feedback = await placeModalFeedback(withFeedback("Look closer"));
  const close = () =>
    dialogOf(feedback)
      ?.querySelector<HTMLButtonElement>('[part="feedback-close"]')
      ?.click();
  close();
  feedback.supports = { ...feedback.supports };
  await feedback.updateComplete;
  expect(dialogOf(feedback)?.open).toBe(false);
  feedback.submissions = 1;
  await feedback.updateComplete;
  expect(dialogOf(feedback)?.open).toBe(true);
});

/** player/rendering#Feedback longer than the screen */
test.for([
  {
    titled: "of its own",
    title: ' title="Nearest planet"',
    focused: "Nearest planet",
  },
  { titled: "of the dialog", title: "", focused: "Feedback" },
])(
  "feedback longer than the screen starts in sight with the focus on a title $titled, and leaves its table to be read as one",
  async ({ title, focused }) => {
    const long = `${"<p>Mercury orbits nearest the Sun.</p>".repeat(100)}<table><tr><th>Planet</th></tr><tr><td>Venus</td></tr></table>`;
    const feedback = await placeModalFeedback(
      withFeedback("").replace(
        "><qti-content-body><p></p>",
        `${title}><qti-content-body>${long}`,
      ),
    );
    const dialog = partOf(feedback, '[part="feedback"]', "dialog");
    expect(dialog.scrollHeight).toBeGreaterThan(dialog.clientHeight);
    const held = feedback.shadowRoot?.activeElement;
    const heading = held?.shadowRoot?.activeElement ?? held;
    expect(heading?.localName).toBe("h2");
    expect(heading?.textContent.trim()).toBe(focused);
    expect(dialog.scrollTop).toBe(0);
    const { top } = dialog.getBoundingClientRect();
    expect(heading?.getBoundingClientRect().top).toBeGreaterThanOrEqual(top);
    await userEvent.keyboard("{Tab}");
    expect(feedback.shadowRoot?.activeElement).toBe(
      partOf(feedback, '[part="feedback-close"]', "control that closes it"),
    );
    const nodes = await accessibleNodes();
    expect(nodes).toContainEqual({
      role: "dialog",
      name: "Feedback",
      description: "",
    });
    expect(nodes.map(({ role }) => role)).toContain("table");
  },
);

test("the dialog is described by a feedback of one paragraph, in the language of the item", async () => {
  const feedback = await placeModalFeedback(
    withFeedback("Merkurius paling dekat").replace(
      'title="Item"',
      'title="Item" xml:lang="id"',
    ),
  );
  const dialog = dialogOf(feedback);
  const described = dialog?.getAttribute("aria-describedby") ?? "";
  const sections = feedback.shadowRoot?.getElementById(described);
  expect(sectionOf(feedback)?.textContent.trim()).toBe(
    "Merkurius paling dekat",
  );
  expect(sections?.firstElementChild?.getAttribute("lang")).toBe("id");
  const nodes = await accessibleNodes();
  expect(nodes.find(({ role }) => role === "dialog")).toEqual({
    role: "dialog",
    name: "Feedback",
    description: "Merkurius paling dekat",
  });
});

test("a paragraph on lines of its own, with words that stand out in it, describes the dialog too", async () => {
  const feedback = await placeModalFeedback(
    withFeedback("x").replace(
      "<p>x</p>",
      "\n<p>Look <strong>closer</strong>.</p>\n",
    ),
  );
  expect(dialogOf(feedback)?.hasAttribute("aria-describedby")).toBe(true);
});

/** player/rendering#Feedback longer than the screen */
test.each([
  ["two paragraphs", "<p>Look closer.</p><p>Mars is red.</p>"],
  ["words beside a paragraph", "Look closer.<p>Mars is red.</p>"],
  [
    "a block of a paragraph and a table",
    "<div><p>Look closer.</p><table><tr><td>Mars</td></tr></table></div>",
  ],
  [
    "a paragraph with a formula",
    '<p>It is <math xmlns="http://www.w3.org/1998/Math/MathML"><mfrac><mn>1</mn><mn>2</mn></mfrac></math>.</p>',
  ],
  [
    "a paragraph with a term that cards explain",
    '<p>Look at its <span data-catalog-idref="orbit">orbit</span>.</p>',
  ],
])("the dialog is not described by %s", async (_, content) => {
  const feedback = await placeModalFeedback(
    withFeedback("x").replace("<p>x</p>", content),
  );
  expect(dialogOf(feedback)?.hasAttribute("aria-describedby")).toBe(false);
});

test("a video of modal feedback shows its captions while they are on", async () => {
  const feedback = await placeModalFeedback(
    withFeedback(
      'Watch <video width="320" height="180"><track kind="captions" src="en.vtt" srclang="en"/></video>',
    ),
  );
  feedback.supports = {
    ...feedback.supports,
    names: new Set(["captions"]),
  };
  await feedback.updateComplete;
  const video = sectionOf(feedback)?.querySelector("video");
  expect([...(video?.textTracks ?? [])].map(({ mode }) => mode)).toEqual([
    "showing",
  ]);
});

/** player/accessibility#Feedback closed by a key held down */
test("Enter pressed twice on the control that closes the feedback, or held down, does not press what opened it again", async () => {
  const check = document.createElement("button");
  placeInPage(check);
  let presses = 0;
  check.addEventListener("click", () => {
    presses += 1;
  });
  check.focus();
  const feedback = await placeModalFeedback(withFeedback("Mercury"));
  const start = performance.now();
  await userEvent.keyboard("{Tab}");
  pressEnterAt(start);
  expect(dialogOf(feedback)?.open).toBe(false);
  expect(document.activeElement).toBe(check);
  pressEnterAt(start);
  const later = performance.now() + DOUBLE_CLICK_MILLISECONDS + 1;
  pressEnterAt(later, true);
  expect(presses).toBe(0);
  pressEnterAt(later);
  expect(presses).toBe(1);
});
