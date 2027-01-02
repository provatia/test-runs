import { useState } from "react";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { CheckboxGroup } from "../../../src/components/checkbox-group.tsx";
import { showScreen } from "../../support.tsx";

/** A role of the group under test. */
type Role = "author" | "invigilator" | "marker";

/** The choices of the group under test. */
const OPTIONS = [
  { value: "author", label: "Author" },
  { value: "invigilator", label: "Invigilator" },
  { value: "marker", label: "Marker", description: "Marks responses." },
] as const;

/** The text of the elements the attribute `name` of `element` refers to. */
function referred(element: Element | null, name: string): (string | null)[] {
  return (element?.getAttribute(name) ?? "")
    .split(" ")
    .map((id) => document.getElementById(id)?.textContent ?? null);
}

test("the space key chooses each choice the Tab key reaches, given in the order shown", async () => {
  const given: (readonly Role[])[] = [];
  function Roles() {
    const [roles, setRoles] = useState<readonly Role[]>(["marker"]);
    return (
      <CheckboxGroup<Role>
        label="Roles"
        options={OPTIONS}
        value={roles}
        onChange={(chosen) => {
          given.push(chosen);
          setRoles(chosen);
        }}
      />
    );
  }
  showScreen(<Roles />);
  await userEvent.keyboard("{Tab}");
  await userEvent.keyboard(" ");
  await userEvent.keyboard("{Tab}{Tab}");
  await userEvent.keyboard(" ");
  expect(given).toEqual([["author", "marker"], ["author"]]);
});

test("the group is named by its label and described by its error, and a choice by what it means", () => {
  const { host } = showScreen(
    <CheckboxGroup<Role>
      label="Roles"
      options={OPTIONS}
      value={[]}
      errorMessage="Choose one role at least."
    />,
  );
  const group = host.querySelector('[role="group"]');
  expect(referred(group, "aria-labelledby")).toEqual(["Roles"]);
  expect(referred(group, "aria-describedby")).toEqual([
    "Choose one role at least.",
  ]);
  const marker = host.querySelector('input[value="marker"]');
  expect(referred(marker, "aria-describedby")).toContain("Marks responses.");
});

test("a choice whose value holds spaces is described by what it means", () => {
  const { host } = showScreen(
    <CheckboxGroup
      label="Rooms"
      options={[
        { value: "Lab 1", label: "Lab 1", description: "20 candidates" },
        { value: "Lab 2", label: "Lab 2", description: "18 candidates" },
      ]}
      value={[]}
    />,
  );
  const described = [...host.querySelectorAll("input")].map((room) =>
    referred(room, "aria-describedby"),
  );
  expect(described).toEqual([["20 candidates"], ["18 candidates"]]);
});
