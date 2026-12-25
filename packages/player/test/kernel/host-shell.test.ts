import { AttemptController, memoryStore } from "@provatia/attempt-controller";
import { startAttemptOf } from "@provatia/kernel-testing/management";
import { TIMING } from "@provatia/kernel-testing/test-packages";
import {
  LIMIT_TEST_MILLISECONDS,
  LIMIT_WAIT_MILLISECONDS,
} from "@provatia/kernel-testing/waits";
import {
  loadLocale,
  ProvatiaItem,
  ProvatiaTimers,
  ResponseChangedEvent,
} from "@provatia/player-components";
import { expect, inject, onTestFinished, test } from "vitest";
import { userEvent } from "vitest/browser";

import { textOf } from "./placed-player.ts";

/** player/composition#Shell assembled by a host */
test(
  "a host's own layout of the item renderer and the timers, without the navigation, shows items and timers, and the host moves the candidate through the attempt controller",
  { timeout: LIMIT_TEST_MILLISECONDS },
  async () => {
    const { candidateSessionToken } = await startAttemptOf(TIMING);
    const controller = await AttemptController.open(
      { baseUrl: inject("kernel"), candidateSessionToken },
      { store: memoryStore() },
    );
    onTestFinished(() => controller.close());

    // The host's layout: the timers beside the item, and a control of its
    // own that moves on.
    const layout = document.createElement("main");
    layout.style.display = "grid";
    const locale = await loadLocale(["en"]);
    const timers = new ProvatiaTimers();
    timers.locale = locale;
    const item = new ProvatiaItem();
    item.locale = locale;
    item.base = inject("kernel");
    const onward = document.createElement("button");
    onward.textContent = "Onward";
    layout.append(timers, item, onward);
    document.body.append(layout);
    onTestFinished(() => layout.remove());
    const show = () => {
      const { snapshot } = controller;
      timers.timers = snapshot.timers;
      item.markup = snapshot.item?.markup;
      item.responses = snapshot.responses;
    };
    show();
    controller.subscribe(show);
    item.addEventListener(ResponseChangedEvent.type, (event) => {
      const shown = controller.snapshot.item;
      if (shown !== undefined) {
        controller.respond(shown.item, event.identifier, event.value);
      }
    });
    onward.addEventListener("click", () => {
      // The test observes the move in what the item renderer shows.
      void controller.navigate({ move: "next" });
    });

    // The first section's time ends 2 s after the attempt starts, which
    // moves the candidate to the second section.
    await expect
      .poll(() => textOf(item, '[slot="prompt"]'))
      .toBe("Which planet is nearest the Sun?");
    // The test's time limit, of 306 s, is shown throughout: the first
    // section's 0:00 lasts only until the kernel applies its deadline, which
    // may come as the countdown reaches it.
    await expect
      .poll(() => textOf(timers, '[part="time"]'))
      .toMatch(/ 05:0[0-6]$/);
    await expect
      .poll(() => textOf(item, '[slot="prompt"]'), {
        timeout: LIMIT_WAIT_MILLISECONDS,
      })
      .toBe("Which planet has the hottest surface?");
    expect(textOf(timers, '[part="time"]')).toMatch(/^0[45]:\d\d$/);
    await userEvent.click(onward);
    await expect
      .poll(() => textOf(item, '[slot="prompt"]'))
      .toBe("Which planet is the largest?");
    expect(document.querySelector("provatia-navigation")).toBeNull();
  },
);
