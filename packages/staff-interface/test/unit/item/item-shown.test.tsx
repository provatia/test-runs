import { findThroughShadowRoots } from "@provatia/browser-testing/shadow-roots";
import { soundOf } from "@provatia/player-components/tone";
import { startTransition, useState } from "react";
import { expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";

import { ItemShown } from "../../../src/item/item-shown.tsx";
import { ENGLISH } from "../../../src/locales/english.ts";
import { buttonOf, press, showScreen } from "../../support.tsx";

/** An essay with a rubric for `view`, and its answer, that asks for `words`. */
function essay(view: string, words = "") {
  return {
    kernel_url: "https://kernel.example/",
    markup: `<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="sky" title="Sky" time-dependent="false" xml:lang="id">
      <qti-response-declaration identifier="ESSAY" cardinality="single" base-type="string"/>
      <qti-item-body>
        <qti-extended-text-interaction response-identifier="ESSAY" ${words}/>
        <qti-rubric-block use="scoring" view="${view}"><qti-content-body><p>Give 3 for scattering.</p></qti-content-body></qti-rubric-block>
      </qti-item-body>
    </qti-assessment-item>`,
    stimuli: [],
    responses: { ESSAY: { base: { string: "The air scatters it." } } },
  };
}

/**
 * platform/staff-interface/results#Rubric beside an answer
 * platform/staff-interface/accessibility#Rubric in another language than the interface
 */
test("what a marker alone reads of an item is named, in the language of the interface, so that it is not taken for the answer", async () => {
  const { show } = showScreen(<ItemShown answered={essay("scorer")} />);
  const guide = page.getByRole("region", { name: ENGLISH.guideForMarkers });
  const rubric = page.getByText("Give 3 for scattering.");
  await expect.element(guide).toBeVisible();
  await expect.element(rubric).toBeVisible();
  const name = guide.getByText(ENGLISH.guideForMarkers).element();
  expect(name.matches(":lang(en)")).toBe(true);
  expect(rubric.element().matches(":lang(id)")).toBe(true);

  show(<ItemShown answered={essay("candidate scorer")} />);
  await expect.poll(() => guide.query()).toBeNull();
  await expect.element(rubric).toBeVisible();
});

/** platform/staff-interface/results#Essay that is too short */
test("beneath an essay stands how many words it has beside how many are asked for, and nothing where none are", async () => {
  const least = 'data-least-words="100"';
  const greatest = 'data-greatest-words="250"';
  const { show } = showScreen(
    <ItemShown answered={essay("scorer", `${least} ${greatest}`)} />,
  );
  const answer = page.getByText("The air scatters it.");
  await expect
    .element(page.getByText("4 words, 100 to 250 asked for"))
    .toBeVisible();
  await expect.element(answer).toBeVisible();
  show(<ItemShown answered={essay("scorer", least)} />);
  await expect
    .element(page.getByText("4 words, at least 100 asked for"))
    .toBeVisible();
  show(<ItemShown answered={essay("scorer", greatest)} />);
  await expect
    .element(page.getByText("4 words, at most 250 asked for"))
    .toBeVisible();

  show(<ItemShown answered={essay("scorer")} />);
  await expect.poll(() => page.getByText("asked for").query()).toBeNull();
  await expect.element(answer).toBeVisible();
});

/** player/rendering#Recording heard again by a marker */
test("the recording of a question, played as often as the candidate might, is silent until staff play it, as often as they like, and counts no other play", async () => {
  const { host } = showScreen(
    <ItemShown
      answered={{
        ...essay("scorer"),
        markup: `<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="sky" title="Sky" time-dependent="false" xml:lang="en">
          <qti-response-declaration identifier="PLAYS" cardinality="single" base-type="integer"/>
          <qti-item-body><qti-media-interaction response-identifier="PLAYS" autostart="true" max-plays="1"><audio src="sky.wav"/></qti-media-interaction></qti-item-body>
        </qti-assessment-item>`,
        responses: { PLAYS: { base: { integer: 1 } } },
      }}
    />,
  );
  await expect.poll(() => findThroughShadowRoots(host, "audio")).toBeDefined();
  const audio = findThroughShadowRoots(host, "audio") as HTMLAudioElement;
  // Its file is not served; a file of sound stands in. A browser plays it only
  // once somebody has pressed something.
  audio.src = URL.createObjectURL(soundOf([440], 0.2));
  expect([audio.controls, audio.autoplay, audio.paused]).toEqual([
    true,
    false,
    true,
  ]);
  await userEvent.click(audio);
  audio.pause();
  const playToItsEnd = async () => {
    const ended = new Promise((resolve) => {
      audio.addEventListener("ended", resolve, { once: true });
    });
    await audio.play();
    await ended;
  };
  await playToItsEnd();
  await playToItsEnd();
  const interaction = audio.closest("provatia-media-interaction");
  expect(interaction?.shadowRoot?.textContent).toContain("1 / 1");
});

/** A row that shows an item once React has time to draw it. */
function Later() {
  const [isOpen, setIsOpen] = useState(false);
  return (
    <>
      <button onClick={() => startTransition(() => setIsOpen(true))}>
        Open
      </button>
      {isOpen ? <ItemShown answered={essay("scorer")} /> : null}
    </>
  );
}

test("an item comes into the page together with the row that shows it", async () => {
  const { host } = showScreen(<Later />);
  const items = await new Promise((resolve) => {
    new MutationObserver(() => {
      resolve(host.querySelectorAll("provatia-item").length);
    }).observe(host, { childList: true, subtree: true });
    press(buttonOf(host, "Open"));
  });
  expect(items).toBe(1);
});
