// The host loads the stylesheet of the tokens, which sizes the components.
import "@provatia/tokens/tokens.css";
import { expect, test } from "vitest";
import { server } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
// Loaded before any item, as it is from a candidate's second item on: so it
// runs before the browser chooses a track by itself.
import "../../../src/accessibility/captions.ts";
import type { ProvatiaItem } from "../../../src/index.ts";
import { bodyRoot, placeItem } from "../../placed-item.ts";
import { turnedOn } from "../../supports.ts";

/** The languages of the tracks that the video of `item` shows. */
function shownTracks(item: ProvatiaItem): string[] {
  return [...(bodyRoot(item).querySelector("video")?.textTracks ?? [])]
    .filter((track) => track.mode === "showing")
    .map((track) => track.language);
}

/** player/accessibility#Captions on from the start */
test("with captions on, each video shows its caption track in the item's language from the start, and the browser's own choice of a track leaves it", async () => {
  const item = placeItem(
    itemMarkup(
      '<video width="320" height="180"><track kind="captions" src="/test/captions.vtt" srclang="fr" label="Français"/><track kind="captions" src="/test/captions.vtt" srclang="en" label="English"/></video>',
    ).replace('title="Item"', 'title="Item" xml:lang="en"'),
  );
  item.base = location.origin;
  item.supports = turnedOn(["captions"]);
  await item.updateComplete;
  expect(shownTracks(item)).toEqual(["en"]);
  // The browser has chosen by the time the captions have come.
  await expect
    .poll(
      () =>
        bodyRoot(item).querySelector<HTMLTrackElement>('[srclang="en"]')
          ?.readyState,
    )
    .toBe(HTMLTrackElement.LOADED);
  expect(shownTracks(item)).toEqual(["en"]);
});

test("with captions on, a subtitle track shown by default is hidden while the captions show, and shown again once they are turned off", async () => {
  const item = placeItem(
    itemMarkup(
      '<video width="320" height="180"><track kind="subtitles" src="fr.vtt" srclang="fr" default=""/><track kind="captions" src="en.vtt" srclang="en"/></video>',
    ).replace('title="Item"', 'title="Item" xml:lang="en"'),
  );
  // WebKit shows subtitles by the settings of the system alone.
  const byDefault = server.browser === "webkit" ? [] : ["fr"];
  await item.updateComplete;
  await expect.poll(() => shownTracks(item)).toEqual(byDefault);
  item.supports = turnedOn(["captions"]);
  await item.updateComplete;
  expect(shownTracks(item)).toEqual(["en"]);
  item.supports = turnedOn([]);
  await item.updateComplete;
  await expect.poll(() => shownTracks(item)).toEqual(byDefault);
});

test("with captions on, a video without a caption track in the item's language shows its first", async () => {
  const item = placeItem(
    itemMarkup(
      '<video width="320" height="180"><track kind="captions" src="fr.vtt" srclang="fr"/><track kind="captions" src="de.vtt" srclang="de"/></video>',
    ).replace('title="Item"', 'title="Item" xml:lang="ja"'),
  );
  item.supports = turnedOn(["captions"]);
  await item.updateComplete;
  const shown = [
    ...(bodyRoot(item).querySelector("video")?.textTracks ?? []),
  ].filter((track) => track.mode === "showing");
  expect(shown.map((track) => track.language)).toEqual(["fr"]);
});

test("captions shown while the support is on are hidden again once it is turned off, and a catalog card's video shows its captions too", async () => {
  const item = placeItem(
    itemMarkup(
      '<p data-catalog-idref="moons">Phobos and Deimos.</p><video width="320" height="180"><track kind="captions" src="en.vtt" srclang="en"/></video>',
    ).replace('title="Item"', 'title="Item" xml:lang="en"'),
  );
  item.catalogCards = [
    {
      document: { kind: "item" },
      catalog: "moons",
      card: '<qti-card xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" support="sign-language"><qti-html-content><video width="320" height="180"><track kind="captions" src="moons.vtt" srclang="en"/></video></qti-html-content></qti-card>',
    },
  ];
  item.supports = turnedOn(["captions", "sign-language"]);
  await item.updateComplete;
  const modes = () =>
    [...bodyRoot(item).querySelectorAll("video")].map((video) =>
      [...video.textTracks].map((track) => track.mode),
    );
  expect(modes()).toEqual([["showing"], ["showing"]]);
  item.supports = turnedOn(["sign-language"]);
  await item.updateComplete;
  expect(modes()).toEqual([["disabled"], ["disabled"]]);
});

test("with captions on, a video shows those of a region of the item's language before those of another language", async () => {
  const item = placeItem(
    itemMarkup(
      '<video width="320" height="180"><track kind="captions" src="fr.vtt" srclang="fr"/><track kind="captions" src="en.vtt" srclang="en-US"/></video>',
    ).replace('title="Item"', 'title="Item" xml:lang="en"'),
  );
  item.supports = turnedOn(["captions"]);
  await item.updateComplete;
  expect(
    [...(bodyRoot(item).querySelector("video")?.textTracks ?? [])].map(
      (track) => track.mode,
    ),
  ).toEqual(["disabled", "showing"]);
});

/** player/accessibility#Captions on from the start */
test("with captions on, the video of a media interaction shows its captions, though the code of the interaction loads later", async () => {
  const item = placeItem(
    itemMarkup(
      '<qti-media-interaction response-identifier="RESPONSE" min-plays="0" max-plays="1" autostart="false"><video width="320" height="180"><track kind="captions" src="fr.vtt" srclang="fr"/><track kind="captions" src="en.vtt" srclang="en"/></video></qti-media-interaction>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="integer"/>',
    ).replace('title="Item"', 'title="Item" xml:lang="en"'),
  );
  item.supports = turnedOn(["captions"]);
  await customElements.whenDefined("provatia-media-interaction");
  await item.updateComplete;
  expect(
    [...(bodyRoot(item).querySelector("video")?.textTracks ?? [])].map(
      (track) => track.mode,
    ),
  ).toEqual(["disabled", "showing"]);
});

/** player/accessibility#Captions prohibited */
test("with captions prohibited, neither a video nor a media interaction offers its caption tracks, and each keeps its other tracks", async () => {
  const tracks =
    '<track kind="captions" src="en.vtt" srclang="en"/><track kind="subtitles" src="fr.vtt" srclang="fr"/>';
  const item = placeItem(
    itemMarkup(
      `<p data-catalog-idref="moons">Phobos and Deimos.</p><video width="320" height="180">${tracks}</video><qti-media-interaction response-identifier="RESPONSE" min-plays="0" max-plays="0" autostart="false" data-qti-media-player-controls="play captions"><video width="320" height="180">${tracks}</video></qti-media-interaction>`,
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="integer"/>',
    ),
  );
  item.catalogCards = [
    {
      document: { kind: "item" },
      catalog: "moons",
      card: `<qti-card xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" support="sign-language"><qti-html-content><video width="320" height="180">${tracks}</video></qti-html-content></qti-card>`,
    },
  ];
  const languages = () =>
    [...bodyRoot(item).querySelectorAll("video")].map((video) =>
      [...video.textTracks].map((track) => track.language),
    );
  item.supports = turnedOn(
    ["sign-language"],
    "<captions/><prohibit-set><captions/></prohibit-set>",
  );
  await item.updateComplete;
  expect(languages()).toEqual([["fr"], ["fr"], ["fr"]]);
  const media = bodyRoot(item).querySelector("provatia-media-interaction");
  await expect
    .poll(() =>
      [...(media?.shadowRoot?.querySelectorAll("#captions option") ?? [])].map(
        (option) => option.textContent.trim(),
      ),
    )
    .toEqual(["Off", "French"]);

  item.supports = turnedOn(["sign-language"]);
  await item.updateComplete;
  expect(languages()).toEqual([
    ["en", "fr"],
    ["en", "fr"],
    ["en", "fr"],
  ]);
});
