import { focusedElement } from "@provatia/browser-testing/shadow-roots";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import { accessibleNodes } from "../../accessibility-tree.ts";
import { bodyRoot, placeItem, renderBody, shown } from "../../placed-item.ts";
import { turnedOn } from "../../supports.ts";

/** player/accessibility#Screen reader suppression */
test("content whose speech is suppressed for screen readers is shown and absent from the accessibility tree", async () => {
  const item = placeItem(
    itemMarkup(
      '<p>Saturn has rings.</p><p data-qti-suppress-tts="screen-reader">Point A</p>',
    ),
  );
  await item.updateComplete;
  const paragraphs = [...bodyRoot(item).querySelectorAll("p")];
  expect(paragraphs.map((paragraph) => paragraph.checkVisibility())).toEqual([
    true,
    true,
  ]);
  const names = (await accessibleNodes()).map(({ name }) => name);
  expect(names).toContain("Saturn has rings.");
  expect(names).not.toContain("Point A");
});

/** player/accessibility#Suppression on a choice */
test("a choice interaction and its choices whose speech is suppressed for screen readers keep their names and their place in the order of focus", async () => {
  const item = placeItem(
    itemMarkup(
      `<qti-choice-interaction response-identifier="RESPONSE" max-choices="0" data-qti-suppress-tts="screen-reader">
        <qti-prompt data-qti-suppress-tts="screen-reader">Diagram labels</qti-prompt>
        <qti-simple-choice identifier="Phobos" data-qti-suppress-tts="screen-reader">Phobos</qti-simple-choice>
        <qti-simple-choice identifier="Deimos" data-qti-suppress-tts="all"><span data-qti-suppress-tts="screen-reader">Deimos</span></qti-simple-choice>
      </qti-choice-interaction>`,
      '<qti-response-declaration identifier="RESPONSE" cardinality="multiple" base-type="identifier"/>',
    ),
  );
  await item.updateComplete;
  const nodes = await accessibleNodes();
  expect(
    nodes.filter(({ role }) => role === "checkbox").map(({ name }) => name),
  ).toEqual(["Phobos", "Deimos"]);
  expect(nodes.map(({ name }) => name)).not.toContain("Diagram labels");
  const reached: (string | null | undefined)[] = [];
  for (let presses = 0; presses < 2; presses += 1) {
    await userEvent.tab();
    reached.push(focusedElement()?.getAttribute("data-choice-identifier"));
  }
  expect(reached).toEqual(["Phobos", "Deimos"]);
});

/** player/accessibility#Suppression around a glossary term */
test("the control of a glossary entry inside content suppressed for screen readers keeps its name and its place in the order of focus", async () => {
  const item = placeItem(
    itemMarkup(
      '<p data-qti-suppress-tts="screen-reader">The orbit is <span data-catalog-idref="accurate">accurate</span>.</p>',
    ),
  );
  item.catalogCards = [
    {
      document: { kind: "item" },
      catalog: "accurate",
      card: '<qti-card xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" support="glossary-on-screen"><qti-html-content>Correct in every detail.</qti-html-content></qti-card>',
    },
  ];
  item.supports = turnedOn(["glossary-on-screen"]);
  await item.updateComplete;
  expect(await accessibleNodes()).toContainEqual(
    expect.objectContaining({ role: "button", name: "Definition of accurate" }),
  );
  await userEvent.tab();
  expect(focusedElement()?.textContent).toBe("Definition of accurate");
});

test("the controls of a recording inside content suppressed for screen readers, a stimulus's body among it, keep their names", async () => {
  const item = placeItem(
    itemMarkup(
      '<div data-qti-suppress-tts="screen-reader"><audio src="/orbit.wav" autoplay="true"/></div>',
    ),
  );
  item.stimuli = [
    {
      identifier: "listening",
      markup:
        '<qti-assessment-stimulus xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="listening" title="Listening"><qti-stimulus-body data-qti-suppress-tts="all"><audio src="/orbit.wav" controls="true"/></qti-stimulus-body></qti-assessment-stimulus>',
    },
  ];
  await item.updateComplete;
  const sliders = (await accessibleNodes()).filter(
    ({ role, name }) => role === "slider" && name === "Volume",
  );
  expect(sliders).toHaveLength(2);
});

test("elements of the HTML subset are rendered with the attributes the subset allows", async () => {
  const { body } = await renderBody(
    itemMarkup(
      '<p class="lead" xml:lang="fr" label="author note" title="dropped">Bonjour <em>monde</em></p>',
    ),
  );
  expect(shown(body)).toBe(
    '<p class="lead" lang="fr" dir="ltr">Bonjour <em>monde</em></p>',
  );
});

test("asset URLs resolve against the kernel's base URL, and other schemes are dropped", async () => {
  const { body } = await renderBody(
    itemMarkup(
      '<p><img src="/v1/assets/grant/root/images/a.png" alt="A"/><img src="javascript:alert(1)" alt="B"/></p>',
    ),
  );
  const [asset, script] = body.querySelectorAll("img");
  expect(asset?.getAttribute("src")).toBe(
    "https://kernel.example/v1/assets/grant/root/images/a.png",
  );
  expect(script?.hasAttribute("src")).toBe(false);
});

/** player/rendering#Content that names a file at another site */
test("content loads nothing from another origin than the kernel's", async () => {
  const other = "https://other.example/file";
  const { body } = await renderBody(
    itemMarkup(
      `<qti-stylesheet href="${other}" type="text/css"/>
      <p xml:base="https://other.example/"><img src="${other}" alt="Mars"/><img src="//other.example/file" alt="Mars"/><img src="\\\\other.example\\file" alt="Mars"/><img src="mars.png" alt="Mars"/></p>
      <picture><source srcset="mars.png 1x, ${other} 2x"/><img src="${other}" alt="Mars"/></picture>
      <audio src="${other}"><source src="${other}"/></audio>
      <video src="${other}" poster="${other}"><track src="${other}"/></video>
      <object data="${other}" type="image/png">Mars</object>
      <p><m:math xmlns:m="http://www.w3.org/1998/Math/MathML" altimg="${other}"><m:mi style="background: url(${other})" href="${other}">x</m:mi><m:mglyph src="${other}"/><m:semantics><m:annotation-xml encoding="SVG1.1"><image xmlns="http://www.w3.org/2000/svg" href="${other}"/></m:annotation-xml></m:semantics></m:math></p>
      <p><s:audio xmlns:s="http://www.w3.org/2001/10/synthesis" src="${other}">Mars</s:audio></p>`,
    ),
  );
  expect(shown(body)).not.toContain("other.example");
  expect(body.querySelectorAll("[src]")).toHaveLength(1);
});

/** player/rendering#Link in an item body */
test("a link is shown as its content, which opens no browsing context", async () => {
  const { body } = await renderBody(
    itemMarkup(
      '<p><a href="https://example.org/" type="text/html" id="source" class="cite">source</a></p>',
    ),
  );
  expect(body.querySelector("a")).toBeNull();
  expect(body.querySelector("p")?.innerHTML).toBe(
    '<span id="source" class="cite">source</span>',
  );
});

test("elements outside the subset are not rendered, nor are their contents", async () => {
  const { body } = await renderBody(
    itemMarkup(
      '<div><script>alert(1)</script><iframe src="https://example.org/"/>kept</div>',
    ),
  );
  expect(shown(body)).toBe("<div>kept</div>");
});

test("event handlers and styles of content are not carried over", async () => {
  const { body } = await renderBody(
    itemMarkup(
      '<p onclick="alert(1)" style="display: none" id="lead">Mars <img src="/v1/assets/grant/root/mars.png" alt="Mars" onerror="alert(2)"/></p>',
    ),
  );
  expect(shown(body)).toBe(
    '<p id="lead">Mars <img src="https://kernel.example/v1/assets/grant/root/mars.png" alt="Mars"></p>',
  );
});

test("a comma in the name of an image of a srcset, or in the parentheses of its descriptor, ends no candidate", async () => {
  const { body } = await renderBody(
    itemMarkup(
      '<picture><source srcset=" /v1/assets/grant/root/phobos,deimos.png 1x (a, b),/v1/assets/grant/root/mars.png,, /v1/assets/grant/root/mars@2x.png 2x "/><img src="/v1/assets/grant/root/mars.png" alt="Mars"/></picture>',
    ),
  );
  expect(body.querySelector("source")?.getAttribute("srcset")).toBe(
    [
      "https://kernel.example/v1/assets/grant/root/phobos,deimos.png 1x (a, b)",
      "https://kernel.example/v1/assets/grant/root/mars.png",
      "https://kernel.example/v1/assets/grant/root/mars@2x.png 2x",
    ].join(", "),
  );
});

test("srcset, poster, and longdesc with a URL other than http or https are dropped", async () => {
  const { body } = await renderBody(
    itemMarkup(
      '<p><img src="/v1/assets/grant/root/mars.png" alt="Mars" longdesc="javascript:alert(1)"/></p><video src="/v1/assets/grant/root/orbit.mp4" poster="javascript:alert(2)"/><picture><source srcset="/v1/assets/grant/root/mars.webp 1x, javascript:alert(3) 2x" type="image/webp"/><img src="/v1/assets/grant/root/mars.png" alt="Mars"/></picture>',
    ),
  );
  expect(body.querySelector("img")?.hasAttribute("longdesc")).toBe(false);
  expect(body.querySelector("video")?.hasAttribute("poster")).toBe(false);
  expect(body.querySelector("source")?.hasAttribute("srcset")).toBe(false);
});
