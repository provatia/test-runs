/**
 * The candidate's actions of the format of the rendering fixtures,
 * `conformance/schemas/rendering-fixture.schema.json`, performed on the
 * components of an item renderer as a candidate would in each modality.
 */
import { expect } from "vitest";
import { userEvent } from "vitest/browser";

import type { ItemAction } from "./fixture-actions.ts";
import {
  activate,
  drag,
  draw,
  type Modality,
  moveCursor,
  reach,
  slide,
  tapAt,
  typeInto,
  typeIntoFrame,
} from "./modalities.ts";
import {
  ADD_PART,
  choicePart,
  interactionPart,
  listPart,
  MEDIA_PART,
  OVERLAY_PART,
  pairPart,
  PLAY_PART,
  SURFACE_PART,
  UP_PART,
} from "./parts.ts";
import { nextEvent } from "@provatia/browser-testing/events";
import {
  allThroughShadowRoots,
  findThroughShadowRoots,
} from "@provatia/browser-testing/shadow-roots";

/**
 * The type of the event an interaction's component dispatches when its
 * response changes, the `ResponseChangedEvent` of
 * `@provatia/player-components`.
 */
const RESPONSE_CHANGED = "provatia-response-changed";

/** The components that drag a choice onto another to associate them. */
const DRAGGING_COMPONENTS = new Set([
  "provatia-gap-match-interaction",
  "provatia-graphic-gap-match-interaction",
]);

/**
 * The element of the interaction bound to `identifier`: its component
 * marks itself with `data-response-identifier`.
 */
function interactionOf(item: HTMLElement, identifier: string): HTMLElement {
  const interaction = findThroughShadowRoots(
    item.shadowRoot ?? item,
    interactionPart(identifier),
  );
  if (interaction === undefined) {
    throw new Error(`no interaction bound to ${identifier} is rendered`);
  }
  return interaction;
}

/** The element of `interaction` that `selector` finds, which `what` names. */
function partOf(
  interaction: HTMLElement,
  selector: string,
  what: string,
): HTMLElement {
  const part = findThroughShadowRoots(interaction, selector);
  if (part === undefined) {
    throw new Error(
      `the interaction bound to ${interaction.dataset["responseIdentifier"] ?? ""} shows no ${what}`,
    );
  }
  return part;
}

/**
 * Whether the choice `choice` is selected: an `input` by its `checked`
 * property, an `option` by its `selected` property, any other element by
 * `aria-checked` or `aria-selected`.
 */
function isSelected(choice: HTMLElement): boolean {
  if (choice instanceof HTMLInputElement) {
    return choice.checked;
  }
  if (choice instanceof HTMLOptionElement) {
    return choice.selected;
  }
  return (
    choice.getAttribute("aria-checked") === "true" ||
    choice.getAttribute("aria-selected") === "true"
  );
}

/**
 * The rows of the list `list` of an order interaction, each a choice by its
 * `data-choice-identifier`, in order.
 */
function rowsOf(interaction: HTMLElement, list: string): HTMLElement[] {
  const shown = findThroughShadowRoots(interaction, listPart(list));
  return shown === undefined
    ? []
    : [...shown.querySelectorAll<HTMLElement>(":scope > li")];
}

/**
 * Moves the row of `identifier` of an order interaction to `index` of the
 * candidate's order, or adds it there: by dragging its handle before the
 * row at that place, or after the last row, with the pointer and by touch;
 * otherwise by its controls, adding it and moving it up. A row the
 * interaction refuses to add or to move stays where it is.
 */
async function place(
  interaction: HTMLElement,
  identifier: string,
  index: number,
  modality: Modality,
): Promise<void> {
  const row = () =>
    partOf(interaction, choicePart(identifier), `choice ${identifier}`);
  const answer = () => rowsOf(interaction, "answer");
  if (modality === "pointer" || modality === "touch") {
    // The upper quarter of the row at the place is before it, the lower
    // quarter of the last row after it.
    const rows = answer();
    const before = rows[index];
    const last = rows.at(-1);
    const list = findThroughShadowRoots(interaction, listPart("answer"));
    const handle = row().querySelector(".handle");
    const [target, at] =
      before !== undefined
        ? [before, { x: 0.5, y: 0.25 }]
        : last !== undefined
          ? [last, { x: 0.5, y: 0.75 }]
          : [list, { x: 0.5, y: 0.5 }];
    if (handle === null || target === undefined) {
      throw new Error(`the row of ${identifier} cannot be dragged`);
    }
    await drag(handle, target, modality, at);
    return;
  }
  if (!answer().includes(row())) {
    const add = row().querySelector(ADD_PART);
    if (add === null) {
      throw new Error(`the row of ${identifier} has no control to add it`);
    }
    await activate(add, modality);
    if (!answer().includes(row())) {
      return;
    }
  }
  // A row moves up a place for each activation, and an interaction that
  // allows no change leaves it.
  while (answer().indexOf(row()) > index) {
    const at = answer().indexOf(row());
    const up = row().querySelector(UP_PART);
    if (up === null) {
      throw new Error(`the row of ${identifier} has no control to move it up`);
    }
    await activate(up, modality);
    if (answer().indexOf(row()) === at) {
      return;
    }
  }
}

/**
 * Arranges `choices` of an order interaction in this order at the start of
 * the candidate's order, placing each in turn; an interaction that lists
 * no order, `[data-list]`, orders its choices as the candidate activates
 * them, so each is activated in turn.
 */
async function arrange(
  interaction: HTMLElement,
  choices: readonly string[],
  modality: Modality,
): Promise<void> {
  if (findThroughShadowRoots(interaction, "[data-list]") === undefined) {
    for (const identifier of choices) {
      await activate(
        partOf(interaction, choicePart(identifier), `choice ${identifier}`),
        modality,
      );
    }
    return;
  }
  for (const [index, identifier] of choices.entries()) {
    await place(interaction, identifier, index, modality);
  }
}

/**
 * Associates the two choices of `pair`: by activating the control of the
 * pair, `[data-pair]`, where the interaction offers one; with the pointer
 * and by touch, by dragging the first, by touch from its handle, `.handle`,
 * where it has one, onto the second, where the component drags its
 * choices; and otherwise by activating the first choice and then
 * the second, unless the first does not show itself picked, `aria-pressed`,
 * and so cannot start a pair.
 */
async function associate(
  interaction: HTMLElement,
  [first, second]: readonly [string, string],
  modality: Modality,
): Promise<void> {
  const control = findThroughShadowRoots(interaction, pairPart(first, second));
  if (control !== undefined) {
    await activate(control, modality);
    return;
  }
  const choice = (identifier: string) =>
    partOf(interaction, choicePart(identifier), `choice ${identifier}`);
  if (
    DRAGGING_COMPONENTS.has(interaction.localName) &&
    (modality === "pointer" || modality === "touch")
  ) {
    const source = choice(first);
    await drag(
      modality === "touch"
        ? (source.querySelector(".handle") ?? source)
        : source,
      choice(second),
      modality,
    );
    return;
  }
  await activate(choice(first), modality);
  if (choice(first).getAttribute("aria-pressed") === "true") {
    await activate(choice(second), modality);
  }
}

/**
 * The image of the object of a position object interaction, `object`, and
 * the point of it that lies on the point the drop records, as fractions of
 * its width and height: the `center-point` of the QTI element the
 * component renders, its `interaction`, in the units of the image's
 * declared size, or its centre.
 */
function anchorOf(
  interaction: HTMLElement,
  object: HTMLElement,
): [Element, { x: number; y: number }] {
  const image = object
    .querySelector("slot")
    ?.assignedElements({ flatten: true })
    .map((element) =>
      element instanceof HTMLImageElement
        ? element
        : element.querySelector("img"),
    )
    .find((element) => element !== null);
  if (image === undefined) {
    throw new Error("the position object interaction shows no object");
  }
  const declared = (
    interaction as { interaction?: Element }
  ).interaction?.getAttribute("center-point");
  const [x, y] = (declared ?? "").trim().split(/\s+/).map(Number);
  if (x === undefined || y === undefined || Number.isNaN(x + y)) {
    return [image, { x: 0.5, y: 0.5 }];
  }
  const width = Number(image.getAttribute("width")) || image.naturalWidth;
  const height = Number(image.getAttribute("height")) || image.naturalHeight;
  return [image, { x: x / width, y: y / height }];
}

/**
 * Marks the point `point` of the image of an interaction, in the image's
 * coordinates, which the `viewBox` of the overlay above it, `.overlay`,
 * states: with the pointer and by touch, by dragging the interaction's
 * object, `.object`, grabbed at its anchor, onto the point where it has
 * one, as a position object interaction does; otherwise by clicking or
 * tapping its surface, `.surface`, or without one the overlay, whose
 * hotspots take the press, where the image shows the point; with the
 * keyboard, by moving the cursor the surface shows from the image's centre
 * with the arrow keys and pressing Enter.
 */
async function mark(
  interaction: HTMLElement,
  [x, y]: readonly [number, number],
  modality: Modality,
): Promise<void> {
  const overlay = partOf(interaction, OVERLAY_PART, "image");
  const surface = findThroughShadowRoots(interaction, SURFACE_PART) ?? overlay;
  const [, , width = 0, height = 0] = (overlay.getAttribute("viewBox") ?? "")
    .split(" ")
    .map(Number);
  if (modality === "keyboard") {
    await moveCursor(
      surface,
      x - Math.round(width / 2),
      y - Math.round(height / 2),
    );
    return;
  }
  const object = findThroughShadowRoots(interaction, ".object");
  if (
    object !== undefined &&
    (modality === "pointer" || modality === "touch")
  ) {
    const [image, grip] = anchorOf(interaction, object);
    await drag(image, overlay, modality, { x: x / width, y: y / height }, grip);
    return;
  }
  overlay.scrollIntoView({ block: "center" });
  const box = overlay.getBoundingClientRect();
  await tapAt(
    surface,
    {
      x: box.left + (x * box.width) / width,
      y: box.top + (y * box.height) / height,
    },
    modality,
  );
}

/**
 * Plays the media of a media interaction to its end by activating its
 * control, `[data-play]`, and waits for the end of the play it starts,
 * which may start after a delay; a control that starts no play, its plays
 * spent, is disabled, and waited on no further.
 */
async function play(
  interaction: HTMLElement,
  modality: Modality,
): Promise<void> {
  const media = partOf(interaction, MEDIA_PART, "media");
  if (!(media instanceof HTMLMediaElement)) {
    throw new Error("the media interaction shows no audio or video");
  }
  const control = partOf(interaction, PLAY_PART, "control of the media");
  const starts = control.getAttribute("aria-disabled") !== "true";
  const ended = nextEvent(media, "ended");
  // The wait is awaited only where a play starts: where the activation
  // fails, or the control starts no play, no end comes, and the wait's
  // failure at its deadline says nothing.
  ended.catch(() => undefined);
  await activate(control, modality);
  if (starts) {
    await ended;
  }
}

/**
 * Chooses `file` for an upload interaction: the browser's choice of a file
 * is no page's to drive, so the file is set on the interaction's file
 * input as the choice sets it, after the keyboard reaches the control that
 * opens the choice, and the driver waits for the response the file gives,
 * which its bytes, read at once, follow.
 */
async function choose(
  interaction: HTMLElement,
  file: { readonly name: string; readonly mime: string; readonly data: string },
  modality: Modality,
): Promise<void> {
  if (modality === "keyboard") {
    await reach(partOf(interaction, "#choose", "control that chooses a file"));
  }
  const input = partOf(interaction, 'input[type="file"]', "file input");
  const bytes = Uint8Array.from(atob(file.data), (character) =>
    character.charCodeAt(0),
  );
  const recorded = nextEvent(interaction, RESPONSE_CHANGED);
  await userEvent.upload(
    input,
    new File([bytes], file.name, { type: file.mime }),
  );
  await recorded;
}

/**
 * The control of the card of `support` that follows the element of `item`
 * showing `text`, which opens the card's content.
 */
function supportControl(
  item: HTMLElement,
  support: string,
  text: string,
): Element {
  const control = allThroughShadowRoots(
    item.shadowRoot ?? item,
    `[data-support="${support}"]`,
  ).find(
    (candidate) =>
      candidate.previousElementSibling?.textContent
        .replaceAll(/\s+/g, " ")
        .trim() === text,
  );
  if (control === undefined) {
    throw new Error(`no control opens the ${support} card at "${text}"`);
  }
  return control;
}

/** Performs `action` on the item in `modality`. */
export async function perform(
  item: HTMLElement,
  action: ItemAction,
  modality: Modality,
): Promise<void> {
  if (action.type === "open") {
    const control = supportControl(item, action.support, action.text);
    // The player hides the control of a support that is not on.
    if (control.checkVisibility()) {
      await activate(control, modality);
    }
    return;
  }
  if (action.type === "listen") {
    await activate(
      partOf(item, '[part="read-aloud"]', "control that reads aloud"),
      modality,
    );
    return;
  }
  const interaction = interactionOf(item, action.interaction);
  switch (action.type) {
    case "reveal":
      await activate(
        partOf(
          interaction,
          `[data-reveal="${action.choice}"]`,
          `control revealing ${action.choice}`,
        ),
        modality,
      );
      return;
    case "select":
    case "deselect": {
      const choice = partOf(
        interaction,
        choicePart(action.choice),
        `choice ${action.choice}`,
      );
      if (isSelected(choice) !== (action.type === "select")) {
        await activate(choice, modality);
      }
      return;
    }
    // The line reader follows the pointer and the focus.
    case "read":
      await activate(
        partOf(
          interaction,
          choicePart(action.choice),
          `choice ${action.choice}`,
        ),
        modality,
      );
      return;
    case "type": {
      // A portable custom interaction shows its field in its frame.
      const frame = findThroughShadowRoots(interaction, "iframe");
      if (frame instanceof HTMLIFrameElement) {
        await typeIntoFrame(frame, action.text, modality);
        return;
      }
      const fields = allThroughShadowRoots(
        interaction.shadowRoot ?? interaction,
        "input, textarea",
      );
      const field = fields[(action.string ?? 1) - 1];
      if (field !== undefined) {
        await typeInto(field, action.text, modality);
      } else if (fields.length === 0) {
        throw new Error(`the interaction ${action.interaction} shows no field`);
      }
      return;
    }
    case "order":
      await arrange(interaction, action.choices, modality);
      return;
    case "associate":
      await associate(interaction, action.pair, modality);
      return;
    case "point":
      await mark(interaction, action.point, modality);
      return;
    case "slide":
      await slide(
        partOf(interaction, 'input[type="range"]', "range"),
        action.value,
        modality,
      );
      return;
    case "play":
      await play(interaction, modality);
      return;
    case "upload":
      await choose(interaction, action.file, modality);
      return;
    case "activate":
      await activate(partOf(interaction, "button", "button"), modality);
      return;
    case "draw": {
      const canvas = partOf(interaction, "canvas", "canvas");
      // It takes a line once its image has loaded.
      await expect.poll(() => canvas.getAttribute("aria-disabled")).toBeNull();
      await draw(canvas, action.points, modality);
      return;
    }
  }
}
