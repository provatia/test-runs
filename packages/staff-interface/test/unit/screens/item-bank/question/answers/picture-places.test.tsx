/** Places on a picture: drawn, moved, sized, named, and given words. */
import "@provatia/tokens/tokens.css";

import { contrastOf } from "@provatia/browser-testing/contrast";
import { expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";

import { ENGLISH } from "../../../../../../src/locales/question/english.ts";
import { ENGLISH as TEXT_EDITOR } from "../../../../../../src/locales/text-editor/english.ts";
import "../../../../../../src/screens/item-bank/question/answers/picture-places.css";
import {
  answerRequests,
  buttonOf,
  drawn,
  heldAnswer,
  press,
  typeAtOnce,
} from "../../../../../support.tsx";
import { chooseFile, chooseFurther, open, write } from "../support.tsx";

/** A question about a map of 400 by 200 pixels, and the requests it saves. */
async function openMap(kind: "labels" | "places") {
  const saved: unknown[] = [];
  answerRequests((path, body) => {
    if (path === "/v1/questions") {
      saved.push(JSON.parse(body ?? ""));
      return Response.json({ id: "itm_1", version: 1 }, { status: 201 });
    }
    return path === "/v1/question-files"
      ? Response.json({ root: "root_1", path: "map.png" }, { status: 201 })
      : { data: [] };
  });
  const shown = await open();
  const { host, textOf } = shown;
  await chooseFurther(shown, kind);
  await expect
    .poll(() => host.querySelector("#question-picture"))
    .not.toBeNull();
  await userEvent.fill(textOf(ENGLISH.text), "Where is the port?");
  return { ...shown, saved };
}

const MAP = `data:image/svg+xml,${encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" width="400" height="200"/>')}`;

/** Chooses a picture, which the browser reads as one of 400 by 200 pixels. */
async function chooseMap(
  host: HTMLElement,
  onLoad: () => void = () => undefined,
): Promise<void> {
  const chooser = host.querySelector<HTMLInputElement>(
    "#question-picture [type=file]",
  );
  if (chooser === null) {
    throw new Error("the question takes no picture");
  }
  const chosen = new DataTransfer();
  chosen.items.add(new File(["x"], "map.png", { type: "image/png" }));
  chooser.files = chosen.files;
  chooser.dispatchEvent(new Event("change", { bubbles: true }));
  await expect
    .poll(() => host.querySelector(".staff-picture > img"))
    .not.toBeNull();
  const image = host.querySelector<HTMLImageElement>(".staff-picture > img");
  if (image === null) {
    throw new Error("the picture is not shown");
  }
  image.addEventListener("load", onLoad, { once: true });
  // No server gives the file, so the picture is drawn here.
  image.src = MAP;
  await expect.poll(() => image.getAttribute("width")).toBe("400");
}

const { onPicture } = ENGLISH;

/** The place with a number on the picture in `host`. */
function placeOn(host: HTMLElement, number: number): SVGElement {
  const found = host.querySelectorAll<SVGElement>(".staff-picture-place");
  const place = found[number - 1];
  if (place === undefined) {
    throw new Error(`there is no place ${String(number)}`);
  }
  return place;
}

/** What is drawn around the place with a number. */
function shapeOn(host: HTMLElement, number: number): Element {
  const shape = placeOn(host, number).firstElementChild;
  if (shape === null) {
    throw new Error("the place is not drawn");
  }
  return shape;
}

/** platform/staff-interface/questions#Place without a pointer */
test("a place is added, moved, sized, named, and marked by the keys alone, and its position is said after each", async () => {
  const { host, labelled, saved } = await openMap("places");
  await chooseMap(host);
  await userEvent.fill(labelled(TEXT_EDITOR.describe(1, 1)), "A map");
  const said = () =>
    [...host.querySelectorAll("[role=status]")].map((each) => each.textContent);
  buttonOf(host, onPicture.addRectangle).focus();
  await userEvent.keyboard("{Enter}");
  await drawn();
  expect(document.activeElement).toBe(placeOn(host, 1));
  expect(said()).toContain(onPicture.standsAt(1, 40, 40, 20, 20));
  await userEvent.keyboard("{ArrowRight}{ArrowRight}{ArrowUp}");
  expect(said()).toContain(onPicture.standsAt(1, 42, 39, 20, 20));
  await userEvent.keyboard("{Shift>}{ArrowLeft}{ArrowDown}{/Shift}");
  expect(said()).toContain(onPicture.standsAt(1, 42, 39, 19, 21));
  await userEvent.fill(labelled(onPicture.nameOf(1)), "By the river");
  expect(placeOn(host, 1).getAttribute("aria-label")).toBe(
    onPicture.placeCalled(1, "By the river"),
  );
  labelled(onPicture.isRight(1)).focus();
  await userEvent.keyboard(" ");
  press(buttonOf(host, ENGLISH.save));
  await expect.poll(() => saved).toHaveLength(1);
  expect(saved[0]).toMatchObject({
    kind: "places",
    picture: { file: "map.png", description: "A map", width: 400, height: 200 },
    places: [
      {
        name: "By the river",
        shape: "rectangle",
        left: 168,
        top: 78,
        width: 76,
        height: 42,
      },
    ],
    choose: { greatest: 1 },
  });
  await expect.poll(() => location.pathname).toBe("/item-bank/itm_1");
});

test("the ring around the place that the keyboard is on lies on a band that it stands out from, whatever the picture shows", async () => {
  const { host } = await openMap("places");
  await chooseMap(host);
  buttonOf(host, onPicture.addRectangle).focus();
  await userEvent.keyboard("{Enter}");
  await drawn();
  const [band = "", ring = ""] = [
    ...placeOn(host, 1).querySelectorAll("[class$=halo], [class$=focus]"),
  ].map((line) => getComputedStyle(line).stroke);
  expect(contrastOf(ring, band)).toBeGreaterThanOrEqual(3);
});

test("a picture described at the moment it is read takes places, and keeps the description", async () => {
  const { host, labelled } = await openMap("places");
  const described = () => labelled(TEXT_EDITOR.describe(1, 1));
  await chooseMap(host, () => typeAtOnce(described(), "A map"));
  expect(described().value).toBe("A map");
  expect(buttonOf(host, onPicture.addRectangle).hasAttribute("disabled")).toBe(
    false,
  );
});

test("what is typed at the moment a file is stored leaves the file where it was chosen", async () => {
  const { host, labelled } = await openMap("places");
  await chooseMap(host);
  const other = heldAnswer();
  answerRequests(() => other.answer);
  buttonOf(host, onPicture.another).focus();
  chooseFile(host.querySelector("#question-picture"), "port.png");
  await drawn();
  expect(document.activeElement).toBe(buttonOf(host, onPicture.another));
  await other.give({ root: "root_1", path: "port.png" }, { status: 201 });
  const described = labelled(TEXT_EDITOR.describe(1, 1));
  typeAtOnce(described, "A port");
  await drawn();
  expect(described.value).toBe("A port");
  expect(host.querySelector(".staff-picture > img")?.getAttribute("src")).toBe(
    "/v1/question-files/root_1/port.png",
  );
});

test("a picture chosen while another is on its way is stored after it, and takes its place", async () => {
  const { host } = await openMap("places");
  const first = heldAnswer();
  const second = { root: "root_1", path: "port.png" };
  const asked = answerRequests(() =>
    asked().length === 1
      ? first.answer
      : Response.json(second, { status: 201 }),
  );
  chooseFile(host.querySelector("#question-picture"), "map.png");
  chooseFile(host.querySelector("#question-picture"), "port.png");
  await first.give({ root: "root_1", path: "map.png" }, { status: 201 });
  const shown = () => host.querySelector(".staff-picture > img");
  await expect
    .poll(() => shown()?.getAttribute("src"))
    .toBe("/v1/question-files/root_1/port.png");
  // The second names the root that the answer to the first gave.
  expect(asked()).toEqual([
    "/v1/question-files",
    "/v1/question-files?root=root_1",
  ]);
});

/** platform/staff-interface/questions#Place without dragging */
test("a place stands where its position in percent says, exactly at every width of the picture", async () => {
  const { host, labelled } = await openMap("places");
  await chooseMap(host);
  press(buttonOf(host, onPicture.addRectangle));
  await drawn();
  await userEvent.fill(labelled(onPicture.left), "40");
  await userEvent.fill(labelled(onPicture.top), "25");
  await userEvent.fill(labelled(onPicture.width), "10");
  await userEvent.fill(labelled(onPicture.height), "10");
  const frame = host.querySelector<HTMLElement>(".staff-picture");
  if (frame === null) {
    throw new Error("the place is on no picture");
  }
  for (const width of [273, 500, 740]) {
    frame.style.width = `${String(width)}px`;
    const picture = frame.getBoundingClientRect();
    const place = shapeOn(host, 1).getBoundingClientRect();
    expect(place.left - picture.left).toBeCloseTo(0.4 * width, 0);
    expect(place.top - picture.top).toBeCloseTo(0.25 * (width / 2), 0);
    expect(place.width).toBeCloseTo(0.1 * width, 0);
    expect(place.height).toBeCloseTo(0.1 * (width / 2), 0);
  }
  await userEvent.fill(labelled(onPicture.left), "95");
  await userEvent.tab();
  expect(labelled(onPicture.left).value).toBe("90");
});

test("a mouse draws a place, moves it, and sizes it, and a press on the picture draws none", async () => {
  const { host } = await openMap("places");
  await chooseMap(host);
  const frame = host.querySelector<HTMLElement>(".staff-picture");
  if (frame === null) {
    throw new Error("the picture is not shown");
  }
  frame.style.width = "400px";
  // The handle is as large as this token says, which no test loads.
  frame.style.setProperty("--provatia-semantic-size-target", "44px");
  frame.scrollIntoView({ block: "center" });
  const mouse = async (
    from: readonly [number, number],
    to: readonly [number, number],
  ) => {
    const { left, top } = frame.getBoundingClientRect();
    const target = document.elementFromPoint(left + from[0], top + from[1]);
    const at = ([x, y]: readonly [number, number], type: string) =>
      new PointerEvent(type, {
        bubbles: true,
        cancelable: true,
        pointerId: 1,
        pointerType: "mouse",
        clientX: left + x,
        clientY: top + y,
      });
    // The browser captures no pointer that a script made.
    frame.setPointerCapture = () => undefined;
    target?.dispatchEvent(at(from, "pointerdown"));
    frame.dispatchEvent(at(to, "pointermove"));
    frame.dispatchEvent(at(to, "pointerup"));
    await drawn();
  };
  await mouse([20, 20], [20, 20]);
  expect(host.querySelector(".staff-picture-place")).toBeNull();
  await mouse([100, 80], [20, 20]);
  const percents = () =>
    [onPicture.left, onPicture.top, onPicture.width, onPicture.height].map(
      (label) =>
        [...host.querySelectorAll("label")]
          .find(({ textContent }) => textContent === label)
          ?.control?.getAttribute("value"),
    );
  expect(percents()).toEqual(["5", "10", "20", "30"]);
  await mouse([60, 50], [100, 70]);
  expect(percents()).toEqual(["15", "20", "20", "30"]);
  await mouse([140, 100], [180, 140]);
  expect(percents()).toEqual(["15", "20", "30", "50"]);
  press(buttonOf(host, onPicture.addCircle));
  await drawn();
  await mouse([380, 190], [340, 100]);
  expect(shapeOn(host, 3).localName).toBe("ellipse");
  expect(percents()).toEqual(["85", "75", "10", undefined]);
});

test("what a picture lacks is a link to where it is entered, a button where one adds it", async () => {
  const { host, saved } = await openMap("labels");
  const follow = async (what: string) => {
    press(buttonOf(host, ENGLISH.save));
    await drawn();
    const link = [...host.querySelectorAll<HTMLElement>("[role=alert] a")].find(
      ({ textContent }) => textContent === what,
    );
    link?.click();
    return document.activeElement;
  };
  expect(await follow(ENGLISH.missing.picture)).toBe(
    buttonOf(host, onPicture.choose),
  );
  await chooseMap(host);
  expect(await follow(ENGLISH.missing.places)).toBe(
    buttonOf(host, onPicture.addRectangle),
  );
  expect(saved).toEqual([]);
});

test("the words of a labelled picture stand on the side its look says", async () => {
  const { host, labelled, textOf, saved } = await openMap("labels");
  await chooseMap(host);
  press(buttonOf(host, onPicture.addRectangle));
  await drawn();
  await userEvent.fill(labelled(ENGLISH.onPicture.nameOf(1)), "The coast");
  await userEvent.fill(
    host.querySelector("#question-picture-shows input") ?? host,
    "A map",
  );
  for (const [index, word] of ["Port", "Mine"].entries()) {
    press(buttonOf(host, ENGLISH.addWord));
    await drawn();
    await userEvent.fill(textOf(ENGLISH.word(index + 1)), word);
  }
  await userEvent.selectOptions(labelled(onPicture.wordOf(1)), "Port");
  const { look } = ENGLISH;
  const row = [...host.querySelectorAll("summary")].find(({ textContent }) =>
    textContent.startsWith(look.title),
  );
  expect(row?.textContent).toBe(`${look.title}Words above`);
  row?.click();
  await userEvent.selectOptions(labelled(look.wordsSide), look.sides.left);
  expect(row?.textContent).toBe(`${look.title}Words on the left`);
  press(buttonOf(host, ENGLISH.save));
  await expect.poll(() => saved).toHaveLength(1);
  expect(saved[0]).toMatchObject({ look: { words_side: "left" } });
  // The page of what was saved follows, and would be that of the next test.
  await expect.poll(() => window.location.pathname).toBe("/item-bank/itm_1");
});

test("two parts with a picture have no name of the page twice, and what the second lacks leads to it", async () => {
  const shown = await open();
  const { host } = shown;
  await write(shown);
  await chooseFurther(shown, "parts");
  const kinds = page.getByLabelText(ENGLISH.kind, { exact: true });
  // The first is that of the question itself.
  await expect.poll(() => kinds.elements()).toHaveLength(3);
  for (const part of [1, 2]) {
    await userEvent.selectOptions(kinds.nth(part), "places");
  }
  const pictures = () => [
    ...host.querySelectorAll<HTMLElement>("[id^=question-part-][id$=-picture]"),
  ];
  await expect.poll(pictures).toHaveLength(2);
  const ids = [...host.querySelectorAll("[id]")].map(({ id }) => id);
  expect(new Set(ids).size).toBe(ids.length);
  press(buttonOf(host, ENGLISH.save));
  await drawn();
  const lacking = [
    ...host.querySelectorAll<HTMLElement>("[role=alert] a"),
  ].filter(({ textContent }) => textContent.endsWith(ENGLISH.missing.picture));
  expect(lacking).toHaveLength(2);
  lacking[1]?.click();
  expect(pictures()[1]?.contains(document.activeElement)).toBe(true);
});
