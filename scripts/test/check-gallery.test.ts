import { expect, test } from "vitest";

import { galleryFindings, unpicturedStories } from "../check-gallery.ts";

test("a component needs an entry, and each state a story or a reason, not both", () => {
  const source = {
    path: "packages/player-components/src/a.ts",
    text: 'customElements.define("a-b", AB);',
  };
  /** The faults of an entry that shows two states and explains `absent`. */
  const faults = (absent: readonly string[]) =>
    galleryFindings(
      [source],
      [
        {
          path: "packages/player-components/gallery/a.stories.ts",
          text: [
            "const META = {",
            '  component: "a-b",',
            "  parameters: { absentStates: {",
            ...absent.map((state) => `    "${state}": "None.",`),
            "  } },",
            "};",
            "export const Default: Story = {};",
            "export const RightToLeft: Story = {};",
          ].join("\n"),
        },
      ],
    ).length;
  const others = ["focused", "selected", "disabled", "invalid"];
  expect(galleryFindings([source], [])).toHaveLength(1);
  const exported = {
    path: "packages/staff-interface/src/components/index.ts",
    text: 'export { Dialog, type DialogProps } from "./dialog.tsx";',
  };
  expect(galleryFindings([exported], [])).toHaveLength(1);
  expect(faults(others)).toBe(0);
  expect(faults(others.slice(1))).toBe(1);
  expect(faults([...others, "default"])).toBe(1);
});

test("a story needs a screenshot", () => {
  const entry = {
    path: "packages/player-components/gallery/a.stories.ts",
    text: [
      "const META = {",
      '  title: "Interactions/Text entry",',
      "};",
      "export const Default: Story = {};",
      "export const RightToLeft: Story = {};",
    ].join("\n"),
  };
  const taken = (name: string) =>
    `packages/player-components/test/gallery/screenshots/interactions-text-entry--${name}--light.png`;
  expect(
    unpicturedStories([entry], [taken("default"), taken("right-to-left")]),
  ).toEqual([]);
  expect(unpicturedStories([entry], [taken("default")])).toEqual([
    {
      place: entry.path,
      message:
        "no screenshot interactions-text-entry--right-to-left--light.png",
    },
  ]);
});
