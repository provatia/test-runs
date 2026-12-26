import type { ReactNode } from "react";
import { expect, test } from "vitest";

import { useEntered } from "../../../src/forms/form.tsx";
import { ENGLISH } from "../../../src/locales/english.ts";
import { showScreen } from "../../support.tsx";

/** What a field entered over a resource shows, as the resource is read. */
function enteredOver<Value>(held: Value) {
  const shown: { value?: Value; says?: string | undefined } = {};
  let enter: (value: Value) => void = () => undefined;
  function Field({ now }: { readonly now: Value }): ReactNode {
    const [value, setValue, says] = useEntered(now);
    shown.value = value;
    shown.says = says;
    enter = setValue;
    return null;
  }
  const { show } = showScreen(<Field now={held} />);
  return {
    shown,
    /** Enters `value`, and waits until the field shows it. */
    enter: async (value: Value) => {
      enter(value);
      await expect.poll(() => shown.value).toEqual(value);
    },
    read: (now: Value) => show(<Field now={now} />),
  };
}

test("a field not changed follows what is read", () => {
  const { shown, read } = enteredOver("Ani");
  read("Ani W.");
  expect(shown).toEqual({ value: "Ani W.", says: undefined });
});

/** platform/staff-interface/actions#Topic changed by two people */
test("what is entered over a value changed meanwhile stays, and its field says to what until both are the same", async () => {
  const { shown, enter, read } = enteredOver("Ani");
  await enter("Ani Wijaya");
  expect(shown.says).toBeUndefined();
  read("Ani W.");
  const says = ENGLISH.changedMeanwhile("Ani W.");
  expect(shown).toEqual({ value: "Ani Wijaya", says });
  // As it was once, which somebody else has changed.
  await enter("Ani");
  expect(shown.says).toBe(says);
  await enter("Ani W.");
  expect(shown.says).toBeUndefined();
  await enter("Budi");
  read("");
  expect(shown).toEqual({
    value: "Budi",
    says: ENGLISH.changedMeanwhile(""),
  });
});

test("what is entered and then stored follows what is read, and says nothing of its own change", async () => {
  const { shown, enter, read } = enteredOver("Ani");
  await enter(" Ani W. ");
  // The platform trims a name.
  read("Ani W.");
  expect(shown).toEqual({ value: "Ani W.", says: undefined });
  read("Budi");
  expect(shown).toEqual({ value: "Budi", says: undefined });
});

/** The needs of a candidate, as a form holds them. */
interface Needs {
  readonly time: string;
  readonly supports: Readonly<Record<string, string>>;
}

/** platform/staff-interface/actions#Access needs changed by two people */
test("of fields entered together, those changed stay and the others follow what is read", async () => {
  const { shown, enter, read } = enteredOver<Needs>({
    time: "none",
    supports: { zoom: "", braille: "", signs: "id" },
  });
  await enter({ time: "none", supports: { zoom: "2", braille: "" } });
  read({ time: "half", supports: { zoom: "", signs: "id", spoken: "" } });
  const followed = { time: "half", supports: { zoom: "2", spoken: "" } };
  expect(shown).toStrictEqual({ value: followed, says: undefined });
  read({ time: "half", supports: { zoom: "3", signs: "id", spoken: "" } });
  const says = ENGLISH.changedMeanwhile();
  expect(shown).toStrictEqual({ value: followed, says });
  read({ time: "double", supports: { zoom: "3", signs: "id", spoken: "" } });
  expect(shown).toStrictEqual({
    value: { ...followed, time: "double" },
    says,
  });
});

test("what is taken away stays away, though all that is left is stored", async () => {
  const { shown, enter, read } = enteredOver<Needs>({
    time: "none",
    supports: { signs: "id" },
  });
  await enter({ time: "none", supports: {} });
  read({ time: "half", supports: { signs: "id" } });
  expect(shown.value).toStrictEqual({ time: "half", supports: {} });
});
