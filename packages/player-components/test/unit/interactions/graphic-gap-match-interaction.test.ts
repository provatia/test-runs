import {
  activate,
  drag,
  MODALITIES,
} from "@provatia/player-testing/modalities";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import {
  handleOf,
  placeInteraction,
  type Placement,
} from "../../placed-item.ts";
import { standInImages } from "../../stand-in-images.ts";

/** A graphic gap match of two planet images and three empty orbits. */
const ORBITS = itemMarkup(
  '<qti-graphic-gap-match-interaction response-identifier="RESPONSE" max-associations="2"><qti-prompt>Place the planets.</qti-prompt><img src="/orbits.svg" alt="Three empty orbits" width="400" height="200"/><qti-gap-img identifier="IMG1" match-max="1"><img src="/saturn.svg" alt="A planet with rings" width="60" height="40"/></qti-gap-img><qti-gap-text identifier="TXT1" match-max="1">Mars</qti-gap-text><qti-associable-hotspot identifier="H1" shape="circle" coords="140,100,30" hotspot-label="Inner orbit" match-max="1"/><qti-associable-hotspot identifier="H2" shape="rect" coords="210,70,270,130" hotspot-label="Middle orbit" match-max="1"/><qti-associable-hotspot identifier="H3" shape="circle" coords="340,100,30" hotspot-label="Outer orbit" match-max="1"/></qti-graphic-gap-match-interaction>',
  '<qti-response-declaration identifier="RESPONSE" cardinality="multiple" base-type="directedPair"/>',
);

/**
 * The interaction of `markup`, placed as `shown` asks, and a way to find
 * its choices and hotspots.
 */
async function placeOrbits(markup = ORBITS, shown?: Placement) {
  const placed = await placeInteraction(
    markup,
    "provatia-graphic-gap-match-interaction",
    shown,
  );
  await standInImages(placed.component);
  const part = (identifier: string) => {
    const found = placed.component.shadowRoot?.querySelector<HTMLElement>(
      `[data-choice-identifier="${identifier}"]`,
    );
    if (!found) {
      throw new Error(`the interaction shows no ${identifier}`);
    }
    return found;
  };
  return { ...placed, part };
}

/**
 * player/rendering#Graphic gap match
 */
test("dragging the gap image IMG1 onto the hotspot H2 records the directed pair IMG1 H2, and the hotspot shows the image in its box", async () => {
  const { component, part, reported } = await placeOrbits();
  await userEvent.dragAndDrop(part("IMG1"), part("H2"));
  expect(reported.get("RESPONSE")).toEqual({
    list: { directedPair: [["IMG1", "H2"]] },
  });
  await component.updateComplete;
  const image = part("H2").querySelector(".held image");
  expect(
    ["x", "y", "width", "height"].map((name) => image?.getAttribute(name)),
  ).toEqual(["210", "70", "60", "60"]);
  expect(image?.getAttribute("href")).toBe("https://kernel.example/saturn.svg");
  expect(
    part("H2").ariaDescribedByElements?.map((shown) =>
      shown.textContent.trim(),
    ),
  ).toEqual(["A planet with rings"]);
  expect(part("IMG1").getAttribute("aria-disabled")).toBe("true");
});

test("a hotspot holding an image is described by the content's descriptions, then by the image, one of empty alternative text named by its identifier", async () => {
  const { component, part } = await placeOrbits(
    ORBITS.replace(
      "<qti-graphic-gap-match-interaction",
      '<p id="orbit-note">Orbits are ellipses.</p><qti-graphic-gap-match-interaction',
    )
      .replace('alt="A planet with rings"', 'alt=""')
      .replace(
        'identifier="H2"',
        'identifier="H2" aria-describedby="orbit-note"',
      ),
  );
  await userEvent.click(part("IMG1"));
  await userEvent.click(part("H2"));
  await component.updateComplete;
  expect(
    part("H2").ariaDescribedByElements?.map((shown) =>
      shown.textContent.trim(),
    ),
  ).toEqual(["Orbits are ellipses.", "IMG1"]);
});

/** `ORBITS`, whose hotspot `H2` takes two choices. */
const WIDE_ORBIT = ORBITS.replace(
  'hotspot-label="Middle orbit" match-max="1"',
  'hotspot-label="Middle orbit" match-max="2"',
);

/** The response that holds each pair of `directedPair`. */
function filled(...directedPair: string[][]) {
  return { RESPONSE: { list: { directedPair } } };
}

/** player/rendering#Last of several choices taken out */
test("pressing a hotspot that holds several choices takes out the one placed last, and a screen reader hears which", async () => {
  const { component, part, reported } = await placeOrbits(WIDE_ORBIT, {
    responses: filled(["IMG1", "H2"], ["TXT1", "H2"]),
  });
  const heard = () =>
    component.shadowRoot?.querySelector('[role="status"]')?.textContent;
  await userEvent.click(part("H2"));
  expect(reported.get("RESPONSE")).toEqual(filled(["IMG1", "H2"]).RESPONSE);
  await component.updateComplete;
  expect(heard()).toBe("“Mars” taken out.");
  await userEvent.click(part("H2"));
  expect(reported.get("RESPONSE")).toEqual({ list: null });
  await component.updateComplete;
  expect(heard()).toBe("“A planet with rings” taken out.");
});

test("a choice for a hotspot that holds as many as it takes is refused by their names", async () => {
  const { component, part, reported } = await placeOrbits(
    WIDE_ORBIT.replace('max-associations="2"', 'max-associations="0"').replace(
      "<qti-associable-hotspot",
      '<qti-gap-text identifier="TXT2" match-max="1">Venus</qti-gap-text><qti-associable-hotspot',
    ),
    { responses: filled(["IMG1", "H2"], ["TXT1", "H2"]) },
  );
  await userEvent.click(part("TXT2"));
  await userEvent.click(part("H2"));
  await component.updateComplete;
  expect(reported.has("RESPONSE")).toBe(false);
  expect(component.querySelector('[slot="messages"]')?.textContent).toBe(
    "The choice “Middle orbit” is already matched with “A planet with rings” and “Mars”.",
  );
});

/** player/accessibility#Letter of another alphabet put on a picture */
test("a hotspot shows a formula put in it on one line, in the letters of the choice, and is named by their alphabet, as is what is told of it", async () => {
  const letter = (identifier: string, attributes: string) =>
    `<qti-gap-text identifier="${identifier}" match-max="1"><math xmlns="http://www.w3.org/1998/Math/MathML"><mi${attributes}>v</mi></math></qti-gap-text>`;
  const { component, part } = await placeOrbits(
    WIDE_ORBIT.replace(
      "<qti-associable-hotspot",
      `${letter("LENGTH", "")}${letter("VECTOR", ' mathvariant="bold"')}<qti-associable-hotspot`,
    ),
    { responses: filled(["LENGTH", "H1"], ["VECTOR", "H2"]) },
  );
  const hotspots = ["H1", "H2"].map(part);
  await expect
    .poll(() =>
      hotspots.map((hotspot) => [
        hotspot.querySelector(".held text")?.textContent,
        hotspot.ariaLabel,
      ]),
    )
    .toEqual([
      ["v", "Inner orbit, v"],
      ["𝐯", "Middle orbit, bold v"],
    ]);
  await userEvent.click(part("H2"));
  await component.updateComplete;
  expect(
    component.shadowRoot?.querySelector('[role="status"]')?.textContent,
  ).toBe("“bold v” taken out.");
});

/** What a screen reader says of `hotspot`: its name, and its descriptions. */
function saidOf(hotspot: HTMLElement) {
  return {
    name: hotspot.ariaLabel,
    descriptions: hotspot.ariaDescribedByElements?.map((shown) =>
      shown.textContent.trim(),
    ),
  };
}

test("a hotspot is named by the texts it shows, after its own name, and described by its images, each told once", async () => {
  const { component, part } = await placeOrbits(
    ORBITS.replace(
      "<qti-associable-hotspot",
      '<qti-gap-text identifier="TXT2" match-max="1">Venus</qti-gap-text><qti-associable-hotspot',
    )
      .replace('max-associations="2"', 'max-associations="3"')
      .replace(
        'hotspot-label="Middle orbit" match-max="1"',
        'hotspot-label="Middle orbit" match-max="3"',
      ),
  );
  const place = async (choice: string) => {
    await userEvent.click(part(choice));
    await userEvent.click(part("H2"));
    await component.updateComplete;
  };
  expect(saidOf(part("H2"))).toEqual({
    name: "Middle orbit",
    descriptions: [],
  });
  await place("TXT1");
  await place("TXT2");
  expect(saidOf(part("H2"))).toEqual({
    name: "Middle orbit, Mars, Venus",
    descriptions: [],
  });
  await place("IMG1");
  expect(saidOf(part("H2"))).toEqual({
    name: "Middle orbit, Mars, Venus",
    descriptions: ["A planet with rings"],
  });
});

test("a hotspot the content names keeps that name, which its text follows, or describes where another element names it", async () => {
  const { component, part } = await placeOrbits(
    ORBITS.replace(
      "<qti-graphic-gap-match-interaction",
      '<p id="orbit-name">The far orbit</p><qti-graphic-gap-match-interaction',
    )
      .replace('identifier="H1"', 'identifier="H1" aria-label="Near"')
      .replace(
        'identifier="H3"',
        'identifier="H3" aria-labelledby="orbit-name"',
      )
      .replace('match-max="1">Mars', 'match-max="2">Mars'),
  );
  for (const hotspot of ["H1", "H3"]) {
    await userEvent.click(part("TXT1"));
    part(hotspot).focus();
    await userEvent.keyboard("{Enter}");
  }
  await component.updateComplete;
  expect(saidOf(part("H1"))).toEqual({
    name: "Near, Mars",
    descriptions: [],
  });
  expect(
    part("H3").ariaLabelledByElements?.map((shown) => shown.textContent),
  ).toEqual(["The far orbit"]);
  expect(saidOf(part("H3")).descriptions).toEqual(["Mars"]);
});

test("without dragging, pressing a choice and then a hotspot places it, and pressing a hotspot with no choice picked empties it", async () => {
  const { component, part, reported } = await placeOrbits();
  await userEvent.click(part("TXT1"));
  expect(part("TXT1").getAttribute("aria-pressed")).toBe("true");
  await userEvent.click(part("H3"));
  expect(reported.get("RESPONSE")).toEqual({
    list: { directedPair: [["TXT1", "H3"]] },
  });
  await component.updateComplete;
  expect(part("H3").querySelector(".held text")?.textContent).toBe("Mars");
  await userEvent.click(part("H3"));
  expect(reported.get("RESPONSE")).toEqual({ list: null });
});

test("read-only, a choice refuses a drag and a press, and a hotspot a press, by the pointer, touch, the keyboard, and tapping", async () => {
  const responses = {
    RESPONSE: { list: { directedPair: [["IMG1", "H1"]] } },
  };
  const { component, part, reported } = await placeOrbits(ORBITS, {
    responses,
    readOnly: true,
  });
  for (const modality of MODALITIES) {
    if (modality === "pointer" || modality === "touch") {
      const choice = part("TXT1");
      await drag(
        modality === "touch" ? handleOf(choice) : choice,
        part("H2"),
        modality,
      );
    }
    for (const identifier of ["TXT1", "H2", "H1"]) {
      await activate(part(identifier), modality);
    }
  }
  expect(part("TXT1").getAttribute("aria-pressed")).toBe("false");
  for (const identifier of ["IMG1", "TXT1", "H1", "H2", "H3"]) {
    expect(part(identifier).getAttribute("aria-disabled")).toBe("true");
  }
  expect(component.response).toEqual(responses.RESPONSE);
  expect(reported).toEqual(new Map());
});

test("in an interaction of the class qti-unselected-hidden, the hotspots are drawn only while a choice is picked", async () => {
  const { component, part } = await placeOrbits(
    ORBITS.replace(
      "<qti-graphic-gap-match-interaction ",
      '<qti-graphic-gap-match-interaction class="qti-unselected-hidden qti-choices-left" ',
    ),
  );
  const stroke = () => {
    const line = part("H1").querySelector(".line");
    if (line === null) {
      throw new Error("the interaction draws no line of H1");
    }
    return getComputedStyle(line).stroke;
  };
  expect(stroke()).toBe("rgba(0, 0, 0, 0)");
  part("TXT1").click();
  await component.updateComplete;
  expect(stroke()).not.toBe("rgba(0, 0, 0, 0)");
});
