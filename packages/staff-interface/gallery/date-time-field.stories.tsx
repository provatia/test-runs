import type { Meta, StoryObj } from "@storybook/react-vite";

import { DateTimeField } from "../src/components/date-time-field.tsx";
import { FocusFrame, RightToLeftFrame } from "./support.tsx";

/**
 * `DateTimeField` is a day, a month, a year, an hour, and a minute, each a
 * labelled field of its own, as the date input of the GOV.UK Design System
 * lays out a date. A staff member enters the time their browser's time
 * zone shows, and the field gives the instant in UTC. The stories enter
 * times in `Asia/Jakarta`, whatever the browser's zone, so that each shows
 * the same time. With `alone` it is one of a date, or of a time of the day.
 */
const META: Meta<typeof DateTimeField> = {
  title: "Controls/Date and time field",
  component: DateTimeField,
  parameters: {
    absentStates: {
      selected:
        "The field holds the time entered, as the Default story shows, and no selection.",
    },
  },
  args: {
    label: "Opens at",
    partLabels: {
      day: "Day",
      month: "Month",
      year: "Year",
      hour: "Hour",
      minute: "Minute",
    },
    value: "2027-01-11T01:00:00Z",
    onChange: () => undefined,
    timeZone: "Asia/Jakarta",
    description: "In your browser's time zone.",
  },
};

export default META;

type Story = StoryObj<typeof DateTimeField>;

/** 2027-01-11 08:00 in Jakarta. */
export const Default: Story = {};

/** The day with the focus, drawn with the focus ring. */
export const Focused: Story = {
  render: (args) => (
    <FocusFrame selector="input">
      <DateTimeField {...args} />
    </FocusFrame>
  ),
};

/** A field that takes no time until it is possible. */
export const Disabled: Story = { args: { isDisabled: true } };

/** A time refused, with the reason. */
export const Invalid: Story = {
  args: {
    label: "Closes at",
    value: "2027-01-11T00:00:00Z",
    errorMessage: "The examination closes after it opens.",
  },
};

/** A date alone, as where records are sought from one day to another. */
export const DateAlone: Story = {
  render: ({ partLabels }) => (
    <DateTimeField
      alone="date"
      label="From"
      partLabels={partLabels}
      value="2027-01-11"
      onChange={() => undefined}
    />
  ),
};

/** A time of the day alone, as where another hour is entered than those offered. */
export const TimeAlone: Story = {
  render: ({ partLabels }) => (
    <DateTimeField
      alone="time"
      label="Another time"
      partLabels={partLabels}
      value="08:30"
      onChange={() => undefined}
    />
  ),
};

/** A field in a page laid out from right to left. */
export const RightToLeft: Story = {
  render: (args) => (
    <RightToLeftFrame>
      <DateTimeField {...args} />
    </RightToLeftFrame>
  ),
};
