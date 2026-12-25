import { expect, onTestFinished, test, vi } from "vitest";

import { ENGLISH } from "../../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../../src/locales/examinations/english.ts";
import { Recording } from "../../../src/shown/recording.tsx";
import { RECORDINGS } from "../../components/recording-player.tsx";
import { buttonOf, showScreen } from "../../support.tsx";

/**
 * platform/marking#Spoken answer marked
 * platform/staff-interface#Slow or lost connection
 */
test("a recorded answer says that it loads, then that there is no connection, and plays once it is read again", async () => {
  const recording = await (await fetch(RECORDINGS.chrome)).blob();
  let lose: (reason: Error) => void = () => undefined;
  const fetching = vi
    .spyOn(window, "fetch")
    .mockImplementationOnce(
      () =>
        new Promise((_, reject) => {
          lose = reject;
        }),
    )
    .mockImplementation(() =>
      Promise.resolve(
        new Response(recording, { headers: { "content-type": "audio/webm" } }),
      ),
    );
  onTestFinished(() => {
    fetching.mockRestore();
  });
  const { host } = showScreen(
    <Recording path="/v1/responses/rsp_1/files/fil_1" label="Recording 1" />,
  );

  // It is said once the wait has taken a second, `src/api/reads.tsx`.
  await expect.poll(() => host.textContent).toBe(ENGLISH.fetching);
  lose(new TypeError("Failed to fetch"));
  await expect.poll(() => host.textContent).toContain(ENGLISH.unavailable);
  buttonOf(host, ENGLISH.retry).click();

  await expect
    .poll(() => host.querySelector(".provatia-audio-place")?.textContent)
    .toBe(ENGLISH.recording.place("0:00", "0:45"));
  expect(host.querySelector('[role="group"]')?.ariaLabel).toBe(
    EXAMINATIONS.marking.recording("1"),
  );
});
