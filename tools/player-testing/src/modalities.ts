/**
 * The ways a candidate operates the player that the tests act in: the
 * pointer of a mouse, touch, the keyboard alone, and taps without dragging.
 */
import { commands, page, server, userEvent } from "vitest/browser";

import type { Action } from "./fixture-actions.ts";
import type {} from "./frame-fields.ts";
import { chromiumProtocol } from "@provatia/browser-testing/chromium-protocol";
import { nextEvent } from "@provatia/browser-testing/events";
import { focusedElement } from "@provatia/browser-testing/shadow-roots";

/**
 * A way of operating the player: `tapping` is touch that never drags, the
 * equivalent a component that drags offers without dragging.
 */
export type Modality = "pointer" | "touch" | "keyboard" | "tapping";

/**
 * Every modality, in the order a fixture runs in them, but the two that only
 * Chromium's protocol can act in where another browser runs the tests.
 */
export const MODALITIES: readonly Modality[] =
  server.browser === "chromium"
    ? ["pointer", "touch", "keyboard", "tapping"]
    : ["pointer", "keyboard"];

/** The interactions whose components drag, by element name. */
const DRAGGING = new Set([
  "qti-drawing-interaction",
  "qti-gap-match-interaction",
  "qti-graphic-gap-match-interaction",
  "qti-order-interaction",
  "qti-position-object-interaction",
]);

/**
 * The presses of Tab after which a control the keyboard has not reached
 * counts as out of its reach, so that an action on it, or a walk through
 * the controls of an item, fails instead of looping. The page of each
 * rendering fixture, and the player's page around each item of the sample
 * test, hold fewer controls, which their runs show by passing.
 */
export const MAX_TAB_PRESSES = 200;

/**
 * The modalities a fixture with `actions` on the item `markup` runs in:
 * the pointer, touch, the keyboard, which reaches a hotspot but no point
 * of it, unless an action presses one, and tapping when an action is on an
 * interaction that drags.
 */
export function modalitiesOf(
  markup: string,
  actions: readonly Action[],
): Modality[] {
  const item = new DOMParser().parseFromString(markup, "application/xml");
  const nameOf = (action: Action) =>
    "interaction" in action
      ? item.querySelector(`[response-identifier="${action.interaction}"]`)
          ?.localName
      : undefined;
  const drags = actions.some((action) => DRAGGING.has(nameOf(action) ?? ""));
  const pressesHotspot = actions.some(
    (action) =>
      action.type === "point" && nameOf(action) === "qti-hotspot-interaction",
  );
  return MODALITIES.filter(
    (modality) =>
      (modality !== "tapping" || drags) &&
      (modality !== "keyboard" || !pressesHotspot),
  );
}

/** Whether the touch screen of the page is emulated. */
let isTouchEmulated = false;

/** The point at the centre of `element`, scrolled into view, in the viewport. */
function centerOf(element: Element): { x: number; y: number } {
  element.scrollIntoView({ block: "center", inline: "center" });
  const { x, y, width, height } = element.getBoundingClientRect();
  return { x: x + width / 2, y: y + height / 2 };
}

/**
 * How long a finger rests where a drag or a stroke ends before it lifts, in
 * milliseconds. A finger that lifts while it moves flicks the page: in
 * Chromium on Linux, a touch that ends at the speed of the emulated moves
 * starts a fling, and the next tap during the fling only stops it, with no
 * click. Resting 100 ms first, a drop or a stroke ends still and is followed
 * by no fling.
 */
const REST_BEFORE_LIFT_MILLISECONDS = 100;

/** The session that touches the screen, its touch emulated. */
async function touchScreen() {
  const session = chromiumProtocol();
  if (!isTouchEmulated) {
    await session.send("Emulation.setTouchEmulationEnabled", {
      enabled: true,
      maxTouchPoints: 1,
    });
    isTouchEmulated = true;
  }
  return session;
}

/** Resolves once `milliseconds` have passed. */
function pass(milliseconds: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, milliseconds));
}

/**
 * The time after which another tap at the same place is no longer the second
 * of a double tap, which the player ignores where it would do another thing
 * than the first, and the distance from which on it is one at another place.
 */
const DOUBLE_TAP_MILLISECONDS = 500;
const DOUBLE_TAP_PIXELS = 24;

/** Where the last tap was, and when. */
let lastTap = { x: 0, y: 0, at: Number.NEGATIVE_INFINITY };

/**
 * Touches the screen at the centre of `element` and lifts the finger, as
 * the Chrome DevTools Protocol's `Input.dispatchTouchEvent` does, from
 * which the browser dispatches touch events, pointer events of the pointer
 * type `touch`, and a click. Resolves once the browser has dispatched the
 * click, which follows the touch events, or, on a disabled control, which
 * takes no click, the end of the touch.
 */
async function tap(element: Element): Promise<void> {
  const session = await touchScreen();
  const isDisabled = element.matches(":disabled");
  const handled = nextEvent(
    isDisabled ? document : element,
    isDisabled ? "touchend" : "click",
  );
  const { x, y } = centerOf(element);
  if (Math.hypot(x - lastTap.x, y - lastTap.y) < DOUBLE_TAP_PIXELS) {
    await pass(lastTap.at + DOUBLE_TAP_MILLISECONDS - performance.now());
  }
  await session.send("Input.dispatchTouchEvent", {
    type: "touchStart",
    touchPoints: [{ x, y }],
  });
  await session.send("Input.dispatchTouchEvent", {
    type: "touchEnd",
    touchPoints: [],
  });
  await handled;
  lastTap = { x, y, at: performance.now() };
}

/**
 * The radio buttons of the group of `radio`: native ones of its form and
 * name in its tree, or those with the role `radio` of the group, the
 * interaction, or the shadow root that holds it, with a roving focus.
 */
function radioGroup(radio: Element): Element[] {
  if (radio instanceof HTMLInputElement && radio.type === "radio") {
    return [
      ...(radio.getRootNode() as ParentNode).querySelectorAll(
        `input[type="radio"][name="${radio.name}"]`,
      ),
    ].filter((other) => (other as HTMLInputElement).form === radio.form);
  }
  if (radio.getAttribute("role") === "radio") {
    const holder =
      radio.closest('[role="radiogroup"], [data-response-identifier]') ??
      (radio.getRootNode() as ParentNode);
    return [...holder.querySelectorAll('[role="radio"]')];
  }
  return [];
}

/** Whether `focused` and `radio` are radio buttons of one group. */
function isRadioOfGroup(focused: Element, radio: Element): boolean {
  return radioGroup(radio).includes(focused);
}

/**
 * Presses the down arrow from a radio button of `radio`'s group until
 * `radio` has the focus.
 */
async function arrowTo(radio: Element): Promise<boolean> {
  const size = radioGroup(radio).length;
  for (let presses = 0; presses < size; presses += 1) {
    if (focusedElement() === radio) {
      return true;
    }
    await userEvent.keyboard("{ArrowDown}");
  }
  return focusedElement() === radio;
}

/**
 * Whether `focused` is `element` or stands within it, across the shadow
 * roots between them, as the button of a control that holds it in a shadow
 * root of its own.
 */
function isWithin(focused: Node, element: Element): boolean {
  for (
    let node: Node | null = focused;
    node !== null;
    node = node instanceof ShadowRoot ? node.host : node.parentNode
  ) {
    if (node === element) {
      return true;
    }
  }
  return false;
}

/**
 * Moves the focus to `element`, or to the control it holds, with the
 * keyboard alone: Tab from the start of the page, then, within a group of
 * radio buttons, which Tab enters at one of them, the arrow keys. Returns
 * whether the focus reached it; a disabled control is never reached, as the
 * keyboard skips it.
 */
export async function reach(element: Element): Promise<boolean> {
  if (element.matches(":disabled")) {
    return false;
  }
  const left = focusedElement() as HTMLElement | null;
  if (left !== null) {
    // A candidate leaves a control by a key, which ends what the player leaves
    // out there as the second of two presses; blur alone does not.
    await userEvent.keyboard("{Shift}");
  }
  // Firefox and WebKit go on from where the focus was last, and at the end of
  // the page out of it for good.
  const start = document.createElement("span");
  start.tabIndex = -1;
  document.body.prepend(start);
  start.focus();
  for (let presses = 0; presses < MAX_TAB_PRESSES; presses += 1) {
    await userEvent.tab();
    start.remove();
    const focused = focusedElement();
    if (focused !== null && isWithin(focused, element)) {
      return true;
    }
    if (focused !== null && isRadioOfGroup(focused, element)) {
      return arrowTo(element);
    }
  }
  throw new Error(`the keyboard does not reach ${element.localName}`);
}

/**
 * The keystrokes that type `text` in the syntax of `userEvent.keyboard`,
 * where `{` and `[` open the name of a key and a line feed is the Enter key.
 */
function keystrokes(text: string): string {
  return text
    .replaceAll("{", "{{")
    .replaceAll("[", "[[")
    .replaceAll("\n", "{Enter}");
}

/**
 * Picks `option` of its `select` in `modality`: with the pointer and by
 * touch, as the browser's list of options does once open, which a page
 * cannot reach; with the keyboard, by reaching the list and typing the
 * first word of the option's text, which selects the first option whose
 * text begins with it without opening the list. A space would open it.
 */
async function pick(
  option: HTMLOptionElement,
  modality: Modality,
): Promise<void> {
  const list = option.closest("select");
  if (list === null) {
    throw new Error("the option is in no list");
  }
  if (modality !== "keyboard") {
    await userEvent.selectOptions(list, option);
    return;
  }
  await reach(list);
  const [word = ""] = option.text.trim().split(/\s/);
  await userEvent.keyboard(keystrokes(word));
}

/**
 * The presses of the arrow keys that move a cursor by `distance` units,
 * by 10 with Shift and then by 1: of `forward` for a positive distance,
 * of `back` for a negative one.
 */
function presses(distance: number, forward: string, back: string): string {
  const key = distance < 0 ? back : forward;
  const steps = Math.abs(distance);
  return `{Shift>}${`{${key}}`.repeat(Math.floor(steps / 10))}{/Shift}${`{${key}}`.repeat(steps % 10)}`;
}

/** The attribute by which Vitest finds an element before any other. */
const TEST_ID = "data-testid";

/**
 * Clicks `element` with the pointer, marked for as long as that takes. Vitest
 * hands Playwright a selector in place of the element, the words of its label
 * where Vitest sees no other element with them. It does not see a name given
 * by `ariaLabelledByElements`, which Playwright reads, so that the words may
 * find two.
 */
async function click(
  element: Element,
  options?: Parameters<typeof userEvent.click>[1],
): Promise<void> {
  element.setAttribute(TEST_ID, "clicked");
  try {
    await userEvent.click(element, options);
  } finally {
    element.removeAttribute(TEST_ID);
  }
}

/**
 * Clicks with the pointer, or touches with a finger, `element` at `at`, a
 * point of the viewport, and resolves once the browser has dispatched the
 * event `answer` that a touch of it ends in: a click, the change of a
 * range, which takes a touch without a click, or the release of a pointer
 * on a canvas, whose component takes a touch before a click.
 */
export async function tapAt(
  element: Element,
  at: { x: number; y: number },
  modality: Modality,
  answer: "click" | "change" | "pointerup" = "click",
): Promise<void> {
  if (modality === "pointer") {
    const box = element.getBoundingClientRect();
    await click(element, {
      position: { x: at.x - box.left, y: at.y - box.top },
    });
    return;
  }
  const session = await touchScreen();
  const answered = nextEvent(element, answer);
  await session.send("Input.dispatchTouchEvent", {
    type: "touchStart",
    touchPoints: [at],
  });
  await session.send("Input.dispatchTouchEvent", {
    type: "touchEnd",
    touchPoints: [],
  });
  await answered;
}

/**
 * Draws on the canvas `canvas` through `points`, in the coordinates of its
 * width and height: with the pointer and by touch, by dragging through
 * them; by tapping, by tapping each in turn; with the keyboard, by moving
 * the pen the canvas shows from its centre with the arrow keys and
 * pressing the space bar at each, then Escape.
 */
export async function draw(
  canvas: HTMLElement,
  points: readonly (readonly [number, number])[],
  modality: Modality,
): Promise<void> {
  if (!(canvas instanceof HTMLCanvasElement)) {
    throw new Error(`the canvas is ${canvas.localName}, not a canvas`);
  }
  if (modality === "keyboard") {
    await reach(canvas);
    let at = [Math.round(canvas.width / 2), Math.round(canvas.height / 2)];
    for (const [x, y] of points) {
      await userEvent.keyboard(
        `${presses(x - (at[0] ?? 0), "ArrowRight", "ArrowLeft")}${presses(y - (at[1] ?? 0), "ArrowDown", "ArrowUp")} `,
      );
      at = [x, y];
    }
    await userEvent.keyboard("{Escape}");
    return;
  }
  canvas.scrollIntoView({ block: "center" });
  const box = canvas.getBoundingClientRect();
  const viewport = points.map(([x, y]) => ({
    x: box.left + (x * box.width) / canvas.width,
    y: box.top + (y * box.height) / canvas.height,
  }));
  if (modality === "tapping") {
    for (const point of viewport) {
      await tapAt(canvas, point, "touch", "pointerup");
    }
    return;
  }
  const session =
    modality === "touch" ? await touchScreen() : chromiumProtocol();
  const send = async (
    type: "start" | "move" | "end",
    at: { x: number; y: number },
  ) => {
    if (modality === "touch") {
      await session.send("Input.dispatchTouchEvent", {
        type: (
          { start: "touchStart", move: "touchMove", end: "touchEnd" } as const
        )[type],
        touchPoints: type === "end" ? [] : [at],
      });
      return;
    }
    await session.send("Input.dispatchMouseEvent", {
      type: (
        {
          start: "mousePressed",
          move: "mouseMoved",
          end: "mouseReleased",
        } as const
      )[type],
      x: at.x,
      y: at.y,
      button: "left",
      buttons: type === "end" ? 0 : 1,
      clickCount: 1,
    });
  };
  const [first, ...rest] = viewport;
  if (first === undefined) {
    return;
  }
  const released = nextEvent(canvas, "pointerup");
  await send("start", first);
  let from = first;
  for (const to of rest) {
    for (const step of [0.25, 0.5, 0.75, 1]) {
      await send("move", {
        x: from.x + (to.x - from.x) * step,
        y: from.y + (to.y - from.y) * step,
      });
    }
    from = to;
  }
  if (modality === "touch") {
    await pass(REST_BEFORE_LIFT_MILLISECONDS);
  }
  await send("end", from);
  await released;
}

/**
 * Moves the range `range` to `value`: with the pointer and by touch, by
 * pressing its track where the value lies, from its minimum at the start of
 * the track in the direction of the text, and with the keyboard, by
 * reaching it and pressing the arrow keys a step at a time.
 */
export async function slide(
  range: HTMLElement,
  value: number,
  modality: Modality,
): Promise<void> {
  if (!(range instanceof HTMLInputElement)) {
    throw new Error(`the range is ${range.localName}, not an input`);
  }
  const min = Number(range.min);
  const max = Number(range.max);
  if (modality === "keyboard") {
    await reach(range);
    const step = Number(range.step) || 1;
    const steps = Math.round((value - Number(range.value)) / step);
    const key = steps < 0 ? "{ArrowDown}" : "{ArrowUp}";
    await userEvent.keyboard(key.repeat(Math.abs(steps)));
    return;
  }
  range.scrollIntoView({ block: "center" });
  const box = range.getBoundingClientRect();
  const fraction = (value - min) / (max - min);
  const { direction, writingMode } = getComputedStyle(range);
  const along = direction === "rtl" ? 1 - fraction : fraction;
  const [x, y] = writingMode === "horizontal-tb" ? [along, 0.5] : [0.5, along];
  await tapAt(
    range,
    { x: box.left + box.width * x, y: box.top + box.height * y },
    modality,
    "change",
  );
}

/**
 * Reaches `surface` with the keyboard, moves the cursor it shows by `dx`
 * and `dy` with the arrow keys, by 10 with Shift and then by 1, and presses
 * Enter.
 */
export async function moveCursor(
  surface: Element,
  dx: number,
  dy: number,
): Promise<void> {
  await reach(surface);
  await userEvent.keyboard(
    `${presses(dx, "ArrowRight", "ArrowLeft")}${presses(dy, "ArrowDown", "ArrowUp")}{Enter}`,
  );
}

/**
 * Drags `source`, grabbed at `grip`, onto `target`, at `at`, each as
 * fractions of its element's width and height from its top left corner,
 * with the pointer of a mouse or by touch, and resolves once the browser
 * has dispatched the release.
 */
export async function drag(
  source: Element,
  target: Element,
  modality: "pointer" | "touch",
  at = { x: 0.5, y: 0.5 },
  grip = { x: 0.5, y: 0.5 },
): Promise<void> {
  if (modality === "pointer") {
    const { width, height } = target.getBoundingClientRect();
    const held = source.getBoundingClientRect();
    await userEvent.dragAndDrop(source, target, {
      sourcePosition: { x: held.width * grip.x, y: held.height * grip.y },
      targetPosition: { x: width * at.x, y: height * at.y },
    });
    return;
  }
  const session = await touchScreen();
  source.scrollIntoView({ block: "center", inline: "center" });
  const held = source.getBoundingClientRect();
  const from = {
    x: held.x + held.width * grip.x,
    y: held.y + held.height * grip.y,
  };
  await session.send("Input.dispatchTouchEvent", {
    type: "touchStart",
    touchPoints: [from],
  });
  target.scrollIntoView({ block: "nearest" });
  const box = target.getBoundingClientRect();
  const to = { x: box.x + box.width * at.x, y: box.y + box.height * at.y };
  for (const step of [0.5, 1]) {
    await session.send("Input.dispatchTouchEvent", {
      type: "touchMove",
      touchPoints: [
        {
          x: from.x + (to.x - from.x) * step,
          y: from.y + (to.y - from.y) * step,
        },
      ],
    });
  }
  const released = nextEvent(document, "pointerup");
  await pass(REST_BEFORE_LIFT_MILLISECONDS);
  await session.send("Input.dispatchTouchEvent", {
    type: "touchEnd",
    touchPoints: [],
  });
  await released;
}

/**
 * Scrolls the page by a finger that lands on `element`, at `share` of its
 * width, and moves up, and resolves once it has lifted. The page is given the
 * room to scroll.
 */
export async function scrollFrom(
  element: Element,
  share: number,
): Promise<void> {
  const room = document.createElement("div");
  room.style.height = "200vh";
  document.body.append(room);
  const session = await touchScreen();
  const { y } = centerOf(element);
  const box = element.getBoundingClientRect();
  const x = box.x + box.width * share;
  const before = scrollY;
  const touch = (type: "touchStart" | "touchMove", up: number) =>
    session.send("Input.dispatchTouchEvent", {
      type,
      touchPoints: [{ x, y: y - up }],
    });
  await touch("touchStart", 0);
  for (let up = 16; up <= 160; up += 16) {
    await touch("touchMove", up);
  }
  await pass(REST_BEFORE_LIFT_MILLISECONDS);
  const lifted = nextEvent(document, "touchend");
  await session.send("Input.dispatchTouchEvent", {
    type: "touchEnd",
    touchPoints: [],
  });
  await lifted;
  const scrolled = scrollY - before;
  room.remove();
  if (scrolled <= 0) {
    throw new Error("the finger did not scroll the page");
  }
}

/**
 * Activates `element` in `modality`: clicks it with the pointer, even when
 * it is disabled, as a candidate may try to; taps it, by touch or tapping;
 * or reaches it with the keyboard and presses the space bar. An option of
 * a list is picked.
 */
export async function activate(
  element: Element,
  modality: Modality,
): Promise<void> {
  if (element instanceof HTMLOptionElement) {
    await pick(element, modality);
    return;
  }
  switch (modality) {
    case "pointer":
      await click(element, { force: true });
      return;
    case "touch":
    case "tapping":
      await tap(element);
      return;
    case "keyboard":
      if (await reach(element)) {
        await userEvent.keyboard(" ");
      }
      return;
  }
}

/**
 * Types `text` into the field the frame `frame` of a portable custom
 * interaction shows, which the page cannot reach into, as typeInto types
 * into a field of the page: in `modality`, the focus reaches the field by
 * a click, a touch at its centre, or Tab, which moves the focus into the
 * frame and to the field, the first control it shows.
 */
export async function typeIntoFrame(
  frame: HTMLIFrameElement,
  text: string,
  modality: Modality,
): Promise<void> {
  switch (modality) {
    case "pointer":
      await page
        .frameLocator(page.elementLocator(frame))
        .getByRole("textbox")
        .click();
      break;
    case "touch":
    case "tapping":
      await touchScreen();
      await commands.tapFrameField();
      break;
    case "keyboard":
      await reach(frame);
      break;
  }
  await userEvent.keyboard(keystrokes(text));
}

/**
 * Types `text` into `field` in `modality`, after moving the focus to it by
 * clicking, tapping, or the keyboard.
 */
export async function typeInto(
  field: Element,
  text: string,
  modality: Modality,
): Promise<void> {
  switch (modality) {
    case "pointer":
      await click(field);
      break;
    case "touch":
    case "tapping":
      await tap(field);
      break;
    case "keyboard":
      await reach(field);
      break;
  }
  await userEvent.keyboard(keystrokes(text));
}
