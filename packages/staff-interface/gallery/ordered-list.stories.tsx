import type { Meta, StoryObj } from "@storybook/react-vite";
import { type ReactNode, useState } from "react";

import { Button } from "../src/components/button.tsx";
import { OrderedList } from "../src/components/ordered-list.tsx";
import { TextField } from "../src/components/text-field.tsx";
import { FocusFrame, NO_RESPONSE, RightToLeftFrame } from "./support.tsx";

/** What every list of the stories shares: its strings, and its order. */
function useOrder(first: readonly string[]) {
  const [items, setItems] = useState(first);
  return {
    items,
    itemKey: (item: string) => item,
    itemName: (item: string) => item,
    moveUpLabel: (name: string) => `Move ${name} up`,
    moveDownLabel: (name: string) => `Move ${name} down`,
    movedText: (name: string, place: number) =>
      `${name} is now number ${String(place)}.`,
    onMove: (from: number, to: number) => {
      setItems((before) => {
        const after = [...before];
        after.splice(to, 0, ...after.splice(from, 1));
        return after;
      });
    },
  };
}

/** The list of the stories: the items of a section of a test. */
function Items(): ReactNode {
  return (
    <OrderedList
      label="Items of Planets"
      {...useOrder(["Moons", "Red planet", "Largest planet"])}
    >
      {(item) => (
        <>
          <span>{item}</span>
          <Button variant="text" label={`Remove ${item}`}>
            Remove
          </Button>
        </>
      )}
    </OrderedList>
  );
}

/** The sections of the part `part`, under its heading. */
function Sections({
  part,
  titles,
}: {
  readonly part: string;
  readonly titles: readonly string[];
}): ReactNode {
  return (
    <OrderedList
      label={`Sections of ${part}`}
      heading={(title) => <h4>{title}</h4>}
      {...useOrder(titles)}
    >
      {(title) => (
        <TextField
          label={`Title of ${title}`}
          value={title}
          onChange={() => undefined}
        />
      )}
    </OrderedList>
  );
}

/**
 * The parts of a test as the assembly screen shows them, each a form under
 * its heading, holding its sections, each a form under a heading of its own.
 */
function Parts(): ReactNode {
  const sections: Record<string, readonly string[]> = {
    "Part 1": ["Section 1", "Section 2"],
    "Part 2": ["Section 3"],
  };
  return (
    <>
      <h2>Sections</h2>
      <OrderedList
        label="Parts"
        heading={(part) => <h3>{part}</h3>}
        {...useOrder(["Part 1", "Part 2"])}
      >
        {(part) => <Sections part={part} titles={sections[part] ?? []} />}
      </OrderedList>
    </>
  );
}

/**
 * `OrderedList` shows entries whose order matters as rows: each numbered,
 * with what it shows, and the buttons Up and Down at its end. A key and a
 * pointer press them alike, the focus stays on the button of the entry
 * moved, so that a second press moves it on, and its new place is
 * announced. What an entry shows is the screen's: its name first, then
 * what is done with it, as a quiet button. An entry that is a form, such as
 * a section of a part, has its heading on the line of its buttons, and the
 * form below.
 */
const META: Meta<typeof OrderedList> = {
  title: "Controls/Ordered list",
  component: OrderedList,
  parameters: {
    absentStates: {
      selected: "The list orders its entries, and holds no selection.",
      disabled:
        "An order that cannot be changed is shown as a table or as text.",
      invalid:
        "The list holds no value to refuse; an entry shows its own refusal.",
      held: NO_RESPONSE,
      "held while the connection is lost": NO_RESPONSE,
      saved: NO_RESPONSE,
      refused: NO_RESPONSE,
      "read-only":
        "An order that cannot be changed is shown by OrderedRows, a table, or text.",
      review: NO_RESPONSE,
    },
  },
  render: () => <Items />,
};

export default META;

type Story = StoryObj<typeof OrderedList>;

/** Three entries: the first moves no higher, and the last no lower. */
export const Default: Story = {};

/** A button that moves an entry with the focus, drawn with the focus ring. */
export const Focused: Story = {
  render: () => (
    <FocusFrame selector='li:nth-child(2) [data-direction="up"] button'>
      <Items />
    </FocusFrame>
  ),
};

/**
 * Entries that are forms, as on the assembly screen: parts, each holding
 * its sections, whose headings are a level lower and a step smaller.
 */
export const Forms: Story = {
  render: () => <Parts />,
};

/** The same on a page as narrow as a phone. */
export const FormsNarrow: Story = {
  render: () => (
    <div style={{ width: "20rem" }}>
      <Parts />
    </div>
  ),
};

/** The list in a page laid out from right to left. */
export const RightToLeft: Story = {
  render: () => (
    <RightToLeftFrame>
      <Items />
    </RightToLeftFrame>
  ),
};

/** The list on a page as narrow as a phone, where the buttons go under. */
export const Narrow: Story = {
  render: () => (
    <div style={{ width: "20rem" }}>
      <Items />
    </div>
  ),
};
