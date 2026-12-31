// The host loads the stylesheet of the tokens, which sizes the components.
import "@provatia/tokens/tokens.css";

import { chromiumProtocol } from "@provatia/browser-testing/chromium-protocol";
import {
  MODALITIES,
  reach,
  scrollFrom,
  slide,
  tapAt,
} from "@provatia/player-testing/modalities";
import { expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import { labelsOf } from "../../accessibility-tree.ts";
import { partOf, placeInteraction, type Placement } from "../../placed-item.ts";
import { resizeViewport } from "../../viewport.ts";

/** A slider from 0 to 10 with a step of 2, bound to an integer. */
const MOONS = itemMarkup(
  '<qti-slider-interaction response-identifier="RESPONSE" lower-bound="0" upper-bound="10" step="2" step-label="true"><qti-prompt>About how many moons?</qti-prompt></qti-slider-interaction>',
  '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="integer"/>',
);

/** The slider of `markup` and its range, placed as `shown` asks. */
async function placeRange(markup: string, shown?: Placement) {
  const placed = await placeInteraction(
    markup,
    "provatia-slider-interaction",
    shown,
  );
  const range = placed.component.shadowRoot?.querySelector("input");
  if (!range) {
    throw new Error("the slider shows no range");
  }
  return { ...placed, range };
}

/**
 * player/rendering#Slider
 */
test("moving a slider with a step of 2 to 6 records 6, and a value between steps cannot be chosen", async () => {
  const { component, range, reported } = await placeRange(MOONS);
  expect([range.min, range.max, range.step]).toEqual(["0", "10", "2"]);
  range.focus();
  await userEvent.keyboard("{ArrowRight}{ArrowRight}{ArrowRight}");
  expect(reported.get("RESPONSE")).toEqual({ base: { integer: 6 } });
  await component.updateComplete;
  expect(component.shadowRoot?.querySelector("output")?.textContent).toBe("6");
  // A press of the track halfway between 4 and 6 records a step.
  await slide(range, 5, "pointer");
  expect([4, 6]).toContainEqual(
    (reported.get("RESPONSE") as { base: { integer: number } }).base.integer,
  );
});

test("read-only, the range is marked aria-readonly and returns to the value recorded from the pointer, touch, the keyboard, and assistive technology", async () => {
  const responses = { RESPONSE: { base: { integer: 4 } } };
  const { component, range, reported } = await placeRange(MOONS, {
    responses,
    readOnly: true,
  });
  for (const modality of MODALITIES) {
    if (modality === "keyboard") {
      await reach(range);
      await userEvent.keyboard("{ArrowRight}{ArrowRight}");
      continue;
    }
    const box = range.getBoundingClientRect();
    await tapAt(
      range,
      { x: box.left + box.width * 0.9, y: box.top + box.height / 2 },
      modality,
      "pointerup",
    );
  }
  // Assistive technology sets the value and dispatches what a move does.
  range.value = "10";
  range.dispatchEvent(new Event("input", { bubbles: true }));
  range.dispatchEvent(new Event("change", { bubbles: true }));
  expect(range.value).toBe("4");
  expect(component.response).toEqual(responses.RESPONSE);
  expect(reported).toEqual(new Map());
  expect(range.getAttribute("aria-readonly")).toBe("true");
});

test("with no response, the range is announced as no answer, and Home at the lower bound or a click of the thumb records the lower bound", async () => {
  for (const commit of ["key", "pointer"]) {
    const { component, range, reported } = await placeRange(MOONS);
    expect(range.getAttribute("aria-valuetext")).toBe("No answer");
    const output = component.shadowRoot?.querySelector("output");
    expect(output?.textContent).toBe("No answer");
    if (commit === "key") {
      range.focus();
      await userEvent.keyboard("{Home}");
    } else {
      const box = range.getBoundingClientRect();
      await userEvent.click(range, {
        position: { x: 1, y: box.height / 2 },
      });
    }
    expect(reported.get("RESPONSE")).toEqual({ base: { integer: 0 } });
    await component.updateComplete;
    expect(range.hasAttribute("aria-valuetext")).toBe(false);
    expect(output?.textContent).toBe("0");
  }
});

/** player/rendering#Pointer released over a slider */
test("a pointer that went down elsewhere and comes up over the range answers nothing", async () => {
  const { component, range, reported } = await placeRange(MOONS);
  const send = (
    type: "mousePressed" | "mouseMoved" | "mouseReleased",
    at: Element,
  ) => {
    const { x, y, width, height } = at.getBoundingClientRect();
    return chromiumProtocol().send("Input.dispatchMouseEvent", {
      type,
      x: x + width / 2,
      y: y + height / 2,
      button: "left",
      buttons: type === "mouseReleased" ? 0 : 1,
      clickCount: 1,
    });
  };
  const released = vi.fn();
  range.addEventListener("pointerup", released);
  await send("mousePressed", partOf(component, "#prompt", "prompt"));
  await send("mouseMoved", range);
  await send("mouseReleased", range);
  expect(released).toHaveBeenCalledOnce();
  expect(reported).toEqual(new Map());
});

/** player/rendering#Page scrolled past a slider */
test("a finger that scrolls the page from the range leaves the slider without an answer, and one given as it is", async () => {
  const { component, range, reported } = await placeRange(MOONS);
  await scrollFrom(range, 0.4);
  expect(reported).toEqual(new Map());
  expect(range.value).toBe("0");
  await component.updateComplete;
  expect(component.shadowRoot?.querySelector("output")?.textContent).toBe(
    "No answer",
  );

  range.focus();
  await userEvent.keyboard("{ArrowRight}");
  const answer = { base: { integer: 2 } };
  expect(reported.get("RESPONSE")).toEqual(answer);
  await scrollFrom(range, 0.9);
  expect(reported.get("RESPONSE")).toEqual(answer);
  expect(range.value).toBe("2");
});

/** The labels of the scale of `component`, in the order of the page. */
function scaleOf(component: Element): (string | undefined)[] {
  return [
    ...(component.shadowRoot?.querySelectorAll(".scale > span") ?? []),
  ].map((mark) => mark.textContent.trim());
}

/**
 * How far along `range`, from its lower bound, the scale of `component` marks
 * 8, between the places its thumb stops at, 8 pixels from each end.
 */
function placeOfEight(component: Element, range: Element): number {
  const mark = [
    ...(component.shadowRoot?.querySelectorAll(".scale > span") ?? []),
  ].find(({ textContent }) => textContent.trim() === "8");
  if (mark === undefined) {
    throw new Error("the scale marks no 8");
  }
  const track = range.getBoundingClientRect();
  const box = mark.getBoundingClientRect();
  return track.width > track.height
    ? (box.left + box.width / 2 - track.left - 8) / (track.width - 16)
    : (track.bottom - 8 - box.top - box.height / 2) / (track.height - 16);
}

/** A slider of an integer, or of `baseType`, with `attributes`. */
function slider(attributes: string, { baseType = "integer" } = {}): string {
  return itemMarkup(
    `<qti-slider-interaction response-identifier="RESPONSE" ${attributes}/>`,
    `<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="${baseType}"/>`,
  );
}

/** player/rendering#Scale of a slider */
test("the scale names the ends of the range, and each step where step-label asks for it", async () => {
  const labelled = await placeRange(MOONS);
  expect(scaleOf(labelled.component)).toEqual(["0", "2", "4", "6", "8", "10"]);
  const plain = await placeRange(slider('lower-bound="0" upper-bound="10"'));
  expect(scaleOf(plain.component)).toEqual(["0", "10"]);
});

test("the scale names both ends where a sum of steps such as 0.1 falls short of the upper bound, or the last step stands before it", async () => {
  const tenths = await placeRange(
    slider('lower-bound="0" upper-bound="0.3" step="0.1" step-label="true"', {
      baseType: "float",
    }),
  );
  expect(scaleOf(tenths.component)).toEqual(["0", "0.1", "0.2", "0.3"]);
  const around = await placeRange(
    slider(
      'lower-bound="-0.3" upper-bound="0.1" step="0.1" step-label="true"',
      {
        baseType: "float",
      },
    ),
  );
  expect(scaleOf(around.component)).toEqual([
    "-0.3",
    "-0.2",
    "-0.1",
    "0",
    "0.1",
  ]);

  const { component, range } = await placeRange(
    slider('lower-bound="0" upper-bound="10" step="4" step-label="true"'),
  );
  expect(scaleOf(component)).toEqual(["0", "4", "8", "10"]);
  expect(placeOfEight(component, range)).toBeCloseTo(0.8, 2);
  const upright = await placeRange(
    slider(
      'lower-bound="0" upper-bound="10" step="4" step-label="true" orientation="vertical"',
    ),
  );
  expect(scaleOf(upright.component)).toEqual(["10", "8", "4", "0"]);
  expect(placeOfEight(upright.component, upright.range)).toBeCloseTo(0.8, 2);
  // Its scale stretches nothing.
  const { range: plain } = await placeRange(
    slider('lower-bound="0" upper-bound="10" step="4" orientation="vertical"'),
  );
  expect(upright.range.offsetHeight).toBe(plain.offsetHeight);
});

/** player/rendering#Slider with more steps than its scale has room for */
test("the scale names its ends alone where the labels of its steps have no room", async () => {
  const { component } = await placeRange(
    slider('lower-bound="0" upper-bound="100" step="10" step-label="true"'),
  );
  expect(scaleOf(component)).toEqual(["0", "100"]);
});

/**
 * player/rendering#Labels of a scale in larger text
 */
test.each([
  ["along the line", 'lower-bound="100" upper-bound="900" step="100"'],
  [
    "down the page",
    'lower-bound="0" upper-bound="10" step="1" orientation="vertical"',
  ],
])(
  "the labels of a scale %s that ran into one another in larger text give way to its ends, and are back in smaller text",
  async (_, attributes) => {
    await resizeViewport(360, 800);
    const { component } = await placeRange(
      slider(`${attributes} step-label="true"`),
    );
    const steps = scaleOf(component);
    expect(steps.length).toBeGreaterThan(8);
    const ends = [steps[0], steps.at(-1)];
    for (const [times, shown] of [
      [2, ends],
      [1, steps],
      [1.5, ends],
    ] as const) {
      component.style.setProperty(
        "--provatia-semantic-font-size-small",
        `${String(14 * times)}px`,
      );
      component.style.fontSize = `${String(16 * times)}px`;
      // WebKit on Linux may draw no frame, and so observe no size, until the
      // page asks for one.
      await expect
        .poll(async () => {
          await new Promise(requestAnimationFrame);
          return scaleOf(component);
        })
        .toEqual(shown);
      // The browser tells of a size once a frame, and of none that is taken
      // back within one, as where the look that follows the first layout
      // finds the larger text already.
      await new Promise(requestAnimationFrame);
    }
  },
);

test("the bounds of an integer are rounded away from the values between them", async () => {
  const { range } = await placeRange(
    slider('lower-bound="0.5" upper-bound="9.5"'),
  );
  expect([range.min, range.max]).toEqual(["0", "10"]);
});

test("each label of the scale stands under the middle of the thumb at its value", async () => {
  const { component, range } = await placeRange(MOONS);
  const box = range.getBoundingClientRect();
  const marks = [
    ...(component.shadowRoot?.querySelectorAll(".scale > span") ?? []),
  ].map((mark) => mark.getBoundingClientRect());
  // A press at a mark's place chooses its value.
  await userEvent.click(range, {
    position: {
      x: (marks[3]?.x ?? 0) + (marks[3]?.width ?? 0) / 2 - box.x,
      y: box.height / 2,
    },
  });
  expect(range.value).toBe("6");
});

test("a float without a step takes any value, and a vertical range runs from the bottom", async () => {
  const { range } = await placeRange(
    itemMarkup(
      '<qti-slider-interaction response-identifier="RESPONSE" lower-bound="0" upper-bound="1" orientation="vertical"/>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="float"/>',
    ),
  );
  expect(range.step).toBe("any");
  expect(getComputedStyle(range).writingMode).toBe("vertical-lr");
  expect(range.getAttribute("dir")).toBe("rtl");
});

test("a slider without a prompt is named by the locale's answer label, in the locale's language", async () => {
  const { range } = await placeRange(
    itemMarkup(
      '<qti-slider-interaction response-identifier="RESPONSE" lower-bound="0" upper-bound="10"/>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="integer"/>',
    ),
  );
  expect(labelsOf(range)).toEqual([{ text: "Answer", language: "en" }]);
});

test("reverse and step-label given as the boolean 1 reverse the range and its scale, and label its steps", async () => {
  const { component, range } = await placeRange(
    slider(
      'lower-bound="0" upper-bound="4" step="2" reverse=" 1 " step-label="1"',
    ),
  );
  expect(range.getAttribute("dir")).toBe("rtl");
  expect(
    component.shadowRoot?.querySelector(".scale")?.getAttribute("dir"),
  ).toBe("rtl");
  expect(scaleOf(component)).toEqual(["0", "2", "4"]);
});

test("a vertical scale names the upper bound at the top, and the lower one there where it is reversed", async () => {
  const depth = 'lower-bound="0" upper-bound="4" orientation="vertical"';
  const { component } = await placeRange(slider(depth));
  expect(scaleOf(component)).toEqual(["4", "0"]);
  const reversed = await placeRange(slider(`${depth} reverse="true"`));
  expect(scaleOf(reversed.component)).toEqual(["0", "4"]);
});

test("the value shown follows the thumb, and is given once it rests", async () => {
  const { component, range, reported } = await placeRange(MOONS);
  const output = component.shadowRoot?.querySelector("output");
  range.value = "6";
  range.dispatchEvent(new Event("input", { bubbles: true }));
  await component.updateComplete;
  expect(output?.textContent.trim()).toBe("6");
  expect(reported.has("RESPONSE")).toBe(false);
  range.dispatchEvent(new Event("change", { bubbles: true }));
  await component.updateComplete;
  expect(output?.textContent.trim()).toBe("6");
  expect(reported.get("RESPONSE")).toEqual({ base: { integer: 6 } });
});

test("a value the candidate still moves to as the interaction turns read-only gives way to the one recorded", async () => {
  const { item, component, range, reported } = await placeRange(MOONS);
  range.value = "6";
  range.dispatchEvent(new Event("input", { bubbles: true }));
  await component.updateComplete;
  item.readOnly = true;
  await item.updateComplete;
  range.dispatchEvent(new Event("change", { bubbles: true }));
  await component.updateComplete;
  expect(reported).toEqual(new Map());
  expect(component.shadowRoot?.querySelector("output")?.textContent).toBe(
    "No answer",
  );
  expect(range.value).toBe("0");
});
