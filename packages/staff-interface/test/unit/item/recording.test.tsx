import { expect, onTestFinished, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import { useLoaded } from "../../../src/api/loading.ts";
import { ReadInPlace } from "../../../src/api/reads.tsx";
import { Recording } from "../../../src/item/recording.tsx";
import { ENGLISH } from "../../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../../src/locales/examinations/english.ts";
import {
  answerRequests,
  buttonOf,
  drawn,
  refused,
  showScreen,
} from "../../support.tsx";
import { RECORDINGS } from "../components/recording-player.tsx";

/**
 * platform/marking#Spoken answer marked
 * platform/staff-interface/loading#Slow or lost connection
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
  onTestFinished(() => fetching.mockRestore());
  const { host } = showScreen(
    <Recording path="/v1/responses/rsp_1/files/fil_1" label="Recording 1" />,
  );

  // It is said once the wait has taken a second, `src/api/reads.tsx`.
  await expect.poll(() => host.textContent).toBe(ENGLISH.fetching);
  lose(new TypeError("Failed to fetch"));
  await expect.poll(() => host.textContent).toContain(ENGLISH.unavailable);
  const again = buttonOf(host, ENGLISH.retry);
  again.focus();
  again.click();

  await expect
    .poll(() => host.querySelector(".provatia-audio-place")?.textContent)
    .toBe(ENGLISH.recording.place("0:00", "0:45"));
  expect(host.querySelector('[role="group"]')?.ariaLabel).toBe(
    EXAMINATIONS.marking.recording("1"),
  );
  expect(document.activeElement).toBe(host.querySelector('[role="group"]'));
});

/** platform/staff-interface/accessibility#Recording read again */
test("the button that reads a recording again keeps the focus while it is awaited or fails, and gives it to the player", async () => {
  const recording = await (await fetch(RECORDINGS.chrome)).blob();
  const answers = [1, 2].map(() => Promise.withResolvers<Response>());
  let asked = 0;
  answerRequests(() => {
    asked += 1;
    return asked === 1
      ? refused(503, "temporarily_unavailable")
      : answers[asked - 2]?.promise;
  });
  const { host } = showScreen(
    <>
      <button type="button">Before</button>
      <Recording path="/v1/responses/rsp_2/files/fil_1" label="Recording 1" />
      <button type="button">After</button>
    </>,
  );
  await expect.poll(() => host.textContent).toContain(ENGLISH.retry);
  const again = buttonOf(host, ENGLISH.retry);
  again.focus();
  await userEvent.keyboard("{Enter}");
  await expect.poll(() => asked).toBe(2);
  await drawn();
  expect(document.activeElement).toBe(again);
  answers[0]?.resolve(refused(503, "temporarily_unavailable"));
  await expect.poll(() => host.querySelector("[role=alert]")).not.toBeNull();
  expect(document.activeElement).toBe(again);

  await userEvent.keyboard("{Enter}");
  await expect.poll(() => asked).toBe(3);
  answers[1]?.resolve(
    new Response(recording, { headers: { "content-type": "audio/webm" } }),
  );
  const player = () => host.querySelector("[role=group]");
  await expect.poll(player).not.toBeNull();
  await expect.poll(() => document.activeElement).toBe(player());
  await expect
    .poll(() => host.querySelector(".provatia-audio-place")?.textContent)
    .toBe(ENGLISH.recording.place("0:00", "0:45"));
  await userEvent.keyboard("{Tab}");
  expect(player()?.contains(document.activeElement)).toBe(true);
});

/**
 * What is read of `path`, beneath what says that it is awaited: a paragraph,
 * and a field that takes the focus by itself where `hasField` holds.
 */
function Beneath({
  path,
  hasField = false,
}: {
  readonly path: string;
  readonly hasField?: boolean;
}) {
  const { value, isEarlier, refusal, retry } = useLoaded<string>(path);
  const isAwaited = value === undefined || isEarlier;
  return (
    <div>
      <ReadInPlace
        isAwaited={isAwaited && refusal === undefined}
        refusal={refusal}
        onRetry={retry}
      />
      {isAwaited ? null : (
        <p>
          {value}
          {hasField ? <input ref={(field) => field?.focus()} /> : null}
        </p>
      )}
    </div>
  );
}

/** platform/staff-interface/accessibility#Recording read again */
test("what is read beneath the button takes the focus from it, unless it went on, and the next read has no button", async () => {
  const answers: (() => unknown)[] = [
    () => refused(500, "internal_error"),
    () => "one",
    () => refused(500, "internal_error"),
    () => "two",
    () => refused(500, "internal_error"),
    () => refused(404, "not_found"),
    () => new Promise(() => undefined),
  ];
  answerRequests(() => answers.shift()?.());
  const { host, show } = showScreen(<Beneath path="/v1/one" />);
  await expect.poll(() => host.textContent).toContain(ENGLISH.retry);
  buttonOf(host, ENGLISH.retry).focus();
  await userEvent.keyboard("{Enter}");
  await expect.poll(() => document.activeElement?.textContent).toBe("one");

  show(<Beneath path="/v1/two" hasField />);
  await expect.poll(() => host.textContent).toContain(ENGLISH.retry);
  buttonOf(host, ENGLISH.retry).focus();
  await userEvent.keyboard("{Enter}");
  await expect.poll(() => host.textContent).toBe("two");
  await drawn();
  expect(document.activeElement).toBe(host.querySelector("input"));

  show(<Beneath path="/v1/three" />);
  await expect.poll(() => host.textContent).toContain(ENGLISH.retry);
  buttonOf(host, ENGLISH.retry).focus();
  await userEvent.keyboard("{Enter}");
  await expect
    .poll(() => document.activeElement?.textContent)
    .toContain(ENGLISH.problems.not_found);
  expect(host.querySelector("button")).toBeNull();

  show(<Beneath path="/v1/four" />);
  await drawn();
  expect(host.querySelector("button")).toBeNull();
});
