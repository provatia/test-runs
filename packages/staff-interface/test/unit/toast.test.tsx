import { type ReactNode, useState } from "react";
import { expect, onTestFinished, test } from "vitest";

import { useOperation } from "../../src/api/operation.ts";
import { ENGLISH } from "../../src/locales/english.ts";
import { questionStrings } from "../../src/locales/part-strings.ts";
import { navigate } from "../../src/navigation/routing.tsx";
import { MissingSummary } from "../../src/screens/item-bank/question/form.tsx";
import { Toasts, useToast } from "../../src/toast.tsx";
import {
  answerRequests,
  buttonOf,
  drawn,
  heldAnswer,
  refused,
  showScreen,
} from "../support.tsx";

/** A screen with members, of whom a press removes the first. */
function Members({ onUndo }: { readonly onUndo: () => void }): ReactNode {
  const say = useToast();
  const [isRemoved, setIsRemoved] = useState(false);
  return (
    <main>
      <h1 tabIndex={-1}>Year 12</h1>
      {isRemoved ? null : (
        <button
          onClick={() => {
            setIsRemoved(true);
            say("Ani is out of the group.", onUndo);
          }}
        >
          Remove Ani
        </button>
      )}
      <button>Remove Budi</button>
    </main>
  );
}

/** The screen, where Ani was just removed, and the number of undos. */
async function removed() {
  window.history.replaceState(null, "", "/candidates/groups/grp_1");
  onTestFinished(() => window.history.replaceState(null, "", "/"));
  const undone: string[] = [];
  const { host } = showScreen(
    <Toasts>
      <Members
        onUndo={() => {
          undone.push("Ani");
        }}
      />
    </Toasts>,
  );
  buttonOf(host, "Remove Ani").click();
  await drawn();
  return { host, undone };
}

test("the focus that came to the button that takes back returns to where it was, or to the heading", async () => {
  const first = await removed();
  const next = buttonOf(first.host, "Remove Budi");
  next.focus();
  buttonOf(first.host, ENGLISH.undo).focus();
  buttonOf(first.host, ENGLISH.undo).click();
  expect(first.undone).toEqual(["Ani"]);
  expect(document.activeElement).toBe(next);
  first.host.remove();

  const second = await removed();
  buttonOf(second.host, ENGLISH.undo).focus();
  buttonOf(second.host, ENGLISH.undo).click();
  expect(document.activeElement).toBe(second.host.querySelector("h1"));
});

/** platform/staff-interface/actions#Group come back to */
test("what was done is said on the next screen too, and is taken back on its own alone, until that is left", async () => {
  const { host } = await removed();
  for (const path of ["/candidates", "/candidates/groups/grp_1"]) {
    navigate(path);
    await drawn();
    expect(host.textContent).toContain("Ani is out of the group.");
    expect(() => buttonOf(host, ENGLISH.undo)).toThrow();
  }
});

/** platform/staff-interface/actions#More time given to a paused candidate */
test("what was done is taken back no longer once something else is sent, also with the pointer on what says it", async () => {
  answerRequests(() => heldAnswer().answer);
  function Candidate(): ReactNode {
    const say = useToast();
    const { send } = useOperation();
    return (
      <>
        <button onClick={() => say("Ani is paused.", () => undefined)}>
          Pause
        </button>
        <button onClick={() => void send("POST", "/v1/time")}>Give</button>
      </>
    );
  }
  const { host } = showScreen(
    <Toasts>
      <Candidate />
    </Toasts>,
  );
  buttonOf(host, "Pause").click();
  await drawn();
  buttonOf(host, ENGLISH.undo).dispatchEvent(
    new PointerEvent("pointerover", { bubbles: true }),
  );
  await drawn();
  buttonOf(host, "Give").click();
  await drawn();
  expect(host.textContent).toContain("Ani is paused.");
  expect(() => buttonOf(host, ENGLISH.undo)).toThrow();
});

/** platform/staff-interface/actions#Refusal after a removal */
test("what was done is said no longer once the next operation is refused, for the first time or again, and what is said after a refusal stays", async () => {
  function Group(): ReactNode {
    const say = useToast();
    const { refuse } = useOperation();
    const remove = () => say("Ani is out of the group.", () => undefined);
    const save = () => refuse("/title");
    return (
      <>
        <button onClick={remove}>Remove Ani</button>
        <button onClick={save}>Save</button>
        <button
          onClick={() => {
            save();
            remove();
          }}
        >
          Save and remove
        </button>
      </>
    );
  }
  const { host } = showScreen(
    <Toasts>
      <Group />
    </Toasts>,
  );
  for (const press of ["Save", "Save"]) {
    buttonOf(host, "Remove Ani").click();
    await drawn();
    expect(host.textContent).toContain("Ani is out of the group.");
    buttonOf(host, press).click();
    await drawn();
    expect(host.textContent).not.toContain("Ani is out of the group.");
  }
  buttonOf(host, "Save and remove").click();
  await drawn();
  expect(host.textContent).toContain("Ani is out of the group.");
});

/** platform/staff-interface/actions#Candidate taken off a draft by mistake */
test("what several requests did, of which one was refused, is said over what was said before them", async () => {
  answerRequests((path) =>
    path === "/v1/time" ? refused(422, "invalid_request") : {},
  );
  function Candidate(): ReactNode {
    const say = useToast();
    const { send } = useOperation();
    const enter = async () => {
      await send("PATCH", "/v1/time");
      await send("PUT", "/v1/score");
      say("Ani is entered without their time.");
    };
    return (
      <>
        <button onClick={() => say("Ani is out.")}>Remove</button>
        <button onClick={() => void enter()}>Enter again</button>
      </>
    );
  }
  const { host } = showScreen(
    <Toasts>
      <Candidate />
    </Toasts>,
  );
  buttonOf(host, "Remove").click();
  await drawn();
  buttonOf(host, "Enter again").click();
  await expect
    .poll(() => host.querySelector("[role=status]")?.textContent)
    .toBe("Ani is entered without their time.");
});

test("what was done is said no longer once a question says what it lacks", async () => {
  await questionStrings.load("en");
  function Question(): ReactNode {
    const say = useToast();
    const [isChecked, setIsChecked] = useState(false);
    return (
      <>
        {isChecked ? <MissingSummary said="Not saved." faults={[]} /> : null}
        <button onClick={() => say("Part 2 is removed.", () => undefined)}>
          Remove part 2
        </button>
        <button onClick={() => setIsChecked(true)}>Save</button>
      </>
    );
  }
  const { host } = showScreen(
    <Toasts>
      <Question />
    </Toasts>,
  );
  buttonOf(host, "Remove part 2").click();
  await drawn();
  expect(host.textContent).toContain("Part 2 is removed.");
  buttonOf(host, "Save").click();
  await drawn();
  expect(host.textContent).not.toContain("Part 2 is removed.");
});
