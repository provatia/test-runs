import type { ReactNode } from "react";
import { expect, test } from "vitest";

import { useEntered } from "../../../src/forms/form.tsx";
import { showScreen } from "../../support.tsx";

/** What a field entered over a resource shows, as the resource is read. */
function enteredOver(held: string, tag: string) {
  const shown: { value?: string; tag?: string | undefined } = {};
  let enter: (value: string) => void = () => undefined;
  function Field(props: {
    readonly held: string;
    readonly tag: string;
    readonly isStale?: boolean;
  }): ReactNode {
    const [value, setValue, enteredTag] = useEntered(props.held, props);
    shown.value = value;
    shown.tag = enteredTag;
    enter = setValue;
    return null;
  }
  const { show } = showScreen(<Field held={held} tag={tag} />);
  return {
    shown,
    enter: (value: string) => {
      enter(value);
    },
    read: (again: string, againTag: string, isStale = false) => {
      show(<Field held={again} tag={againTag} isStale={isStale} />);
    },
  };
}

test("a field not changed follows what is read", () => {
  const { shown, read } = enteredOver("Ani", '"1"');
  read("Ani W.", '"2"');
  expect(shown).toEqual({ value: "Ani W.", tag: '"2"' });
});

/** platform/staff-interface#Settings changed by two people */
test("what is entered stays on what it was entered over, until a change is refused for another's", async () => {
  const { shown, enter, read } = enteredOver("Ani", '"1"');
  enter("Ani Wijaya");
  await expect.poll(() => shown.value).toBe("Ani Wijaya");
  read("Ani W.", '"2"');
  expect(shown).toEqual({ value: "Ani Wijaya", tag: '"1"' });
  read("Ani W.", '"2"', true);
  expect(shown).toEqual({ value: "Ani Wijaya", tag: '"2"' });
});

test("what is entered and then read as it was entered follows what is read", async () => {
  const { shown, enter, read } = enteredOver("Ani", '"1"');
  enter("Ani W.");
  await expect.poll(() => shown.value).toBe("Ani W.");
  read("Ani W.", '"2"');
  read("Budi", '"3"');
  expect(shown).toEqual({ value: "Budi", tag: '"3"' });
});
