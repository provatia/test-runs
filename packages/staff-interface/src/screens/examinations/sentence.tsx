/**
 * An examination as one sentence, whose blanks are what it cannot be held
 * without: the test, who takes it, when, for how long, and what they see
 * afterwards. What has a usual answer is filled in with it, and a blank
 * without one is highlighted.
 */
import type { CandidatesRead, Group, Test } from "@provatia/platform-client";
import {
  Fragment,
  type ReactNode,
  useLayoutEffect,
  useRef,
  useState,
} from "react";

import { type Every, useEvery, usePages } from "../../api/lists.ts";
import { ReadInPlace } from "../../api/reads.tsx";
import {
  type Act,
  Button,
  CheckboxGroup,
  Popover,
} from "../../components/index.ts";
import {
  describedBy,
  FieldNotes,
  useFieldIds,
} from "../../components/field-parts.tsx";
import { CommittedField } from "../../forms/committed-field.tsx";
import { byName } from "../../language/by-name.ts";
import { sentenceCase } from "../../language/sentence-case.ts";
import { SearchField } from "../../lists/search-field.tsx";
import { useSteady } from "../../lists/steady.tsx";
import { useLanguage } from "../../locales/localization.tsx";
import { examinationsStrings } from "../../locales/part-strings.ts";
import { currentTime } from "../../time/current.ts";
import {
  shownClock,
  shownDay,
  shownEnd,
  shownMinutes,
} from "../../time/shown.ts";
import { localTimeZone } from "@provatia/player-components/time-zone";
import { MINUTE_MILLISECONDS } from "../../time/units.ts";
import {
  instantOf,
  type WallClock,
  wallClockOf,
} from "../../time/wall-clock.ts";
import { holding } from "./filtered.ts";
import { madeOf } from "./offered.ts";
import { READS, type Settings } from "./settings/settings.ts";
import { WayToGroups } from "./way-to-groups.tsx";

/** The hours most examinations start at. */
const HOURS = [7, 8, 9, 10, 11, 13, 14, 15, 16];

/** For how many minutes an examination is usually open. */
const LENGTHS = [30, 60, 90, 120, 180, 240, 480];

/**
 * How many days are offered by name: a week, in which no weekday comes twice.
 * Any other is entered as a date.
 */
const DAYS = 7;

/**
 * The minutes beyond which an examination is said to be open until a time,
 * which then stays as its opening is moved.
 */
const LONGEST_MINUTES = 480;

/** The most minutes that are taken: those of a year. */
const MOST_MINUTES = 365 * 24 * 60;

/**
 * The most groups that the sentence and the title of an examination name; of
 * more, the sentence says how many. Chosen so that the classes of one teacher
 * are named.
 */
export const GROUPS_NAMED = 5;

/** The date `clock` shows, as a date field has it. */
function dateOf({ year, month, day }: WallClock): string {
  return [year, month, day]
    .map((part) => String(part).padStart(2, "0"))
    .join("-");
}

/** The day of the date `entered`, as a date field has it. */
function dayOf(entered: string): Pick<WallClock, "year" | "month" | "day"> {
  const [year = 0, month = 0, day = 0] = entered.split("-").map(Number);
  return { year, month, day };
}

/**
 * Who takes the examination: the candidates of one or more groups, or those
 * who are entered once it is made.
 */
export type Takers = readonly Group[] | "later";

/** The groups chosen of `takers`. */
export function groupsOf(takers: Takers | undefined): readonly Group[] {
  return takers === undefined || takers === "later" ? [] : takers;
}

/** A thing that may be chosen. */
interface Option<Value> {
  readonly value: Value;
  readonly label: string;
  /** What tells it from another with its label, under that. */
  readonly note?: string;
}

/** The choice of one of `options`, in a popover. */
export function Options<Value>({
  options,
  isRow = false,
  isAwaitingOthers = false,
  staysOpen = isAwaitingOthers,
  isChosen,
  onChoose,
}: {
  readonly options: readonly Option<Value>[];
  /** Whether they stand beside each other, as many as fit. */
  readonly isRow?: boolean;
  /** Whether other options are awaited, and none of these is chosen. */
  readonly isAwaitingOthers?: boolean;
  /** Whether a choice leaves the popover open, which has more to say. */
  readonly staysOpen?: boolean;
  readonly isChosen?: (value: Value) => boolean;
  readonly onChoose: Act<[value: Value]>;
}): ReactNode {
  const [list, leaveOut] = useSteady<HTMLUListElement>();
  return (
    <ul
      ref={list}
      className={isRow ? "staff-options staff-options-row" : "staff-options"}
      onClickCapture={leaveOut}
      aria-busy={isAwaitingOthers}
      data-stays-open={staysOpen || undefined}
    >
      {options.map(({ value, label, note }, index) => (
        // By its place, the option that has the focus keeps it as the list
        // that is awaited comes.
        <li key={index}>
          <button
            type="button"
            className="provatia-button"
            data-variant="text"
            aria-current={isChosen?.(value) === true ? true : undefined}
            aria-disabled={isAwaitingOthers ? true : undefined}
            onClick={() => {
              if (!isAwaitingOthers) {
                onChoose(value);
              }
            }}
          >
            {note === undefined ? (
              label
            ) : (
              <span className="staff-option-told">
                <span>{label}</span> <small>{note}</small>
              </span>
            )}
          </button>
        </li>
      ))}
    </ul>
  );
}

/** Another date, or time of the day, than those offered. */
function Another(
  field: Omit<Parameters<typeof CommittedField>[0], "isRequired">,
): ReactNode {
  return (
    <div className="staff-another">
      <CommittedField {...field} isRequired />
    </div>
  );
}

/** Whether an examination may be open for the minutes `entered`. */
function isOpenFor(entered: string): boolean {
  return (
    /^\d+$/.test(entered) &&
    Number(entered) >= 1 &&
    Number(entered) <= MOST_MINUTES
  );
}

/**
 * Another number of minutes than those offered, which counts as it is typed.
 * One that is none stays in the field, which says so once it is left, and a
 * form that holds it is not sent.
 */
function OtherMinutes({
  minutes,
  choice,
  onEnter,
}: {
  /** Those that count. */
  readonly minutes: number;
  /** Changes as something is chosen in the place of what the field holds. */
  readonly choice: number;
  readonly onEnter: (minutes: number) => void;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const ids = useFieldIds();
  const [held, setHeld] = useState({ minutes, choice });
  const [entered, setEntered] = useState(String(minutes));
  const [left, setLeft] = useState<string>();
  const isOne = isOpenFor(entered);
  if (held.minutes !== minutes || held.choice !== choice) {
    setHeld({ minutes, choice });
    // What does not count waits to be corrected, whatever moved the opening.
    if (isOne || held.choice !== choice) {
      setEntered(String(minutes));
    }
  }
  const rule =
    !isOne && left === entered
      ? words.anotherLengthRule(MOST_MINUTES)
      : undefined;
  return (
    <div className="staff-another" data-uncounted={!isOne || undefined}>
      <label htmlFor={ids.control}>{words.anotherLength}</label>
      <input
        id={ids.control}
        className="provatia-field-control"
        type="number"
        min={1}
        max={MOST_MINUTES}
        value={entered}
        aria-invalid={rule === undefined ? undefined : true}
        aria-describedby={describedBy(ids, undefined, rule)}
        onChange={({ target: { value } }) => {
          setEntered(value);
          if (isOpenFor(value)) {
            onEnter(Number(value));
          }
        }}
        onBlur={() => setLeft(entered)}
        onKeyDown={(event) => {
          // The popover is ended by Enter, and stays open to say what is wrong.
          if (event.key === "Enter" && !isOne) {
            event.preventDefault();
            setLeft(entered);
          }
        }}
      />
      <FieldNotes ids={ids} description={undefined} errorMessage={rule} />
    </div>
  );
}

/** The choice of a test of the item bank. */
export function TestChoice({
  onChoose,
}: {
  readonly onChoose: (test: Test) => void;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const language = useLanguage();
  const [sought, setSought] = useState("");
  const tests = usePages<Test>(
    sought === ""
      ? "/v1/tests"
      : `/v1/tests?${new URLSearchParams({ title: sought }).toString()}`,
    { isAside: true },
  );
  const hasNone = tests.rows === undefined || tests.rows.length === 0;
  const search = useRef<HTMLDivElement>(null);
  // The option that had the focus goes with the list it was of.
  useLayoutEffect(() => {
    if (hasNone && document.activeElement === document.body) {
      search.current?.querySelector("input")?.focus();
    }
  }, [hasNone]);
  return (
    <>
      <div ref={search}>
        <SearchField label={words.findTest} onSearch={setSought} />
      </div>
      <ReadInPlace
        isAwaited={
          (tests.rows === undefined || tests.isOfEarlierList) &&
          tests.refusal === undefined
        }
        refusal={tests.refusal}
        onRetry={tests.retry}
      />
      <p role="status">
        {tests.rows?.length !== 0
          ? null
          : sought === ""
            ? words.noTestYet
            : words.noSuchTest}
      </p>
      {hasNone ? null : (
        <Options
          options={tests.rows.map((test) => ({
            value: test,
            label: test.title,
            note: sentenceCase(madeOf(test, words, language), language),
          }))}
          isAwaitingOthers={tests.isOfEarlierList}
          onChoose={onChoose}
        />
      )}
    </>
  );
}

const nameOf = ({ name }: Group) => name;

const useGroups = () => useEvery<Group>("/v1/groups", { isAside: true });

/**
 * What `children` makes of the groups by their names, once all are read, or of
 * those that a part of a name finds.
 */
function EveryGroup({
  every: { entries: groups, isRead, refusal, retry },
  children,
}: {
  readonly every: Every<Group>;
  readonly children: (groups: readonly Group[]) => ReactNode;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const language = useLanguage();
  const [sought, setSought] = useState("");
  const found = byName(holding(groups, nameOf, sought), nameOf, language);
  return (
    <>
      <ReadInPlace isAwaited={!isRead} refusal={refusal} onRetry={retry} />
      {groups.length < 10 ? null : (
        <SearchField label={words.findGroup} onSearch={setSought} />
      )}
      <p role="status">
        {!isRead || found.length > 0
          ? null
          : groups.length === 0
            ? words.noGroup
            : words.noSuchGroup}
      </p>
      {isRead && groups.length === 0 ? <WayToGroups /> : null}
      {!isRead || found.length === 0 ? null : children(found)}
    </>
  );
}

export function GroupChoice({
  onChoose,
  ...stays
}: {
  readonly onChoose: Act<[group: Group]>;
  /** Whether the choice leaves the popover open, which has more to say. */
  readonly staysOpen: boolean;
}): ReactNode {
  return (
    <EveryGroup every={useGroups()}>
      {(groups) => (
        <Options
          options={groups.map((group) => ({ value: group, label: group.name }))}
          onChoose={onChoose}
          {...stays}
        />
      )}
    </EveryGroup>
  );
}

/** The choice of one or more of `every` group, of which `takers` are chosen. */
function GroupsChoice({
  every,
  takers,
  onChoose,
}: {
  readonly every: Every<Group>;
  readonly takers: Takers | undefined;
  readonly onChoose: (takers: Takers | undefined) => void;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const language = useLanguage();
  const chosen = groupsOf(takers);
  return (
    <EveryGroup every={every}>
      {(groups) => {
        /** Has `ticked` chosen of those shown, and of the others who was. */
        const choose = (ticked: readonly Group[]) => {
          const shown = new Set(groups.map(({ id }) => id));
          const all = [...chosen.filter(({ id }) => !shown.has(id)), ...ticked];
          onChoose(
            all.length === 0 ? undefined : byName(all, nameOf, language),
          );
        };
        return (
          <>
            {groups.length === 1 ? null : (
              <Button variant="text" onPress={() => choose(groups)}>
                {words.allGroups(groups.length)}
              </Button>
            )}
            <CheckboxGroup
              label={words.whom}
              isLabelHidden
              options={groups.map(({ id, name }) => ({
                value: id,
                label: name,
              }))}
              value={chosen.map(({ id }) => id)}
              onChange={(ids) => {
                choose(groups.filter(({ id }) => ids.includes(id)));
              }}
            />
          </>
        );
      }}
    </EveryGroup>
  );
}

/** The sentence of `settings`, whose blanks change it. */
export function Sentence({
  settings,
  test,
  takers,
  onTest,
  onTakers,
  onChange,
}: {
  readonly settings: Settings;
  readonly test: Test | undefined;
  readonly takers: Takers | undefined;
  readonly onTest: (test: Test) => void;
  readonly onTakers: (takers: Takers | undefined) => void;
  readonly onChange: (settings: Partial<Settings>) => void;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const language = useLanguage();
  // Read with the sentence, so that they are there as their choice opens, and
  // the first of it has the focus.
  const groups = useGroups();
  const zone = localTimeZone();
  const { opensAt, closesAt } = settings;
  const clock = wallClockOf(opensAt, zone);
  const minutes =
    (Date.parse(closesAt) - Date.parse(opensAt)) / MINUTE_MILLISECONDS;
  const present = () =>
    wallClockOf(new Date(currentTime()).toISOString(), zone);
  const now = present();
  // By the calendar, since a day on which a clock changes has 23 hours or 25.
  const days = Array.from({ length: DAYS }, (_, index) =>
    new Date(Date.UTC(now.year, now.month - 1, now.day + index))
      .toISOString()
      .slice(0, 10),
  );
  const [today] = days;
  const isToday = dateOf(clock) === today;
  const hours = isToday ? HOURS.filter((hour) => hour > now.hour) : HOURS;
  const isUntil = minutes > LONGEST_MINUTES;
  const last = (length: number, from = opensAt) => {
    onChange({
      opensAt: from,
      closesAt: new Date(
        Date.parse(from) + length * MINUTE_MILLISECONDS,
      ).toISOString(),
    });
  };
  const open = (given: Partial<WallClock>) => {
    const opens = instantOf({ ...clock, ...given }, zone);
    if (opens === undefined) {
      return;
    }
    if (isUntil && Date.parse(opens) < Date.parse(closesAt)) {
      onChange({ opensAt: opens });
    } else {
      last(isUntil ? LONGEST_MINUTES : minutes, opens);
    }
  };
  /** Opens it on `day`, at once where that is today and its time has passed. */
  const openOn = (day: string) => {
    const opens = instantOf({ ...clock, ...dayOf(day) }, zone);
    const hasPassed = opens !== undefined && Date.parse(opens) < currentTime();
    open(day === today && hasPassed ? present() : dayOf(day));
  };
  // How often something offered was chosen in each blank with a field, which
  // then holds that, in the place of what was entered in it and refused.
  const [choices, setChoices] = useState({
    day: 0,
    time: 0,
    length: 0,
    minutes: 0,
  });
  const chosenIn = (blank: keyof typeof choices) => {
    setChoices((before) => ({ ...before, [blank]: before[blank] + 1 }));
  };
  const two = (part: number) => String(part).padStart(2, "0");
  const at = (given: Partial<WallClock>) =>
    instantOf({ ...clock, ...given }, zone) ?? opensAt;

  const blanks: Readonly<Record<string, ReactNode>> = {
    test: (
      <Popover
        look={test === undefined ? "open" : "blank"}
        label={test?.title ?? words.whichTest}
      >
        <TestChoice onChoose={onTest} />
      </Popover>
    ),
    takers: (
      <Popover
        look={takers === undefined ? "open" : "blank"}
        label={
          takers === undefined
            ? words.whom
            : takers === "later"
              ? words.laterChosen
              : takers.length > GROUPS_NAMED
                ? words.groupCount(takers.length)
                : new Intl.ListFormat(language).format(takers.map(nameOf))
        }
      >
        <GroupsChoice every={groups} takers={takers} onChoose={onTakers} />
        <Button variant="text" onPress={() => onTakers("later")}>
          {words.later}
        </Button>
      </Popover>
    ),
    day: (
      <Popover look="blank" label={shownDay(opensAt, language)}>
        <Options
          options={days.map((day) => ({
            value: day,
            label: sentenceCase(shownDay(at(dayOf(day)), language), language),
          }))}
          isChosen={(day) => day === dateOf(clock)}
          onChoose={(day) => {
            chosenIn("day");
            openOn(day);
          }}
        />
        <Another
          key={choices.day}
          alone="date"
          label={words.anotherDay}
          value={dateOf(clock)}
          onCommit={openOn}
        />
      </Popover>
    ),
    time: (
      <Popover look="blank" label={shownClock(opensAt, language)}>
        <Options<number | "now">
          isRow
          options={[
            ...(isToday ? [{ value: "now" as const, label: words.now }] : []),
            ...hours.map((hour) => ({
              value: hour,
              label: shownClock(at({ hour, minute: 0 }), language),
            })),
          ]}
          isChosen={(hour) => hour === clock.hour && clock.minute === 0}
          onChoose={(hour) => {
            chosenIn("time");
            open(hour === "now" ? present() : { hour, minute: 0 });
          }}
        />
        <Another
          key={choices.time}
          alone="time"
          label={words.anotherTime}
          value={`${two(clock.hour)}:${two(clock.minute)}`}
          onCommit={(entered) => {
            const [hour = 0, minute = 0] = entered.split(":").map(Number);
            open({ hour, minute });
          }}
        />
      </Popover>
    ),
    length: (
      <Popover
        look="blank"
        label={
          isUntil
            ? words.until(shownEnd(closesAt, language))
            : words.lasting(shownMinutes(minutes, language))
        }
      >
        <Options
          options={LENGTHS.map((length) => ({
            value: length,
            label: shownMinutes(length, language),
          }))}
          isChosen={(length) => length === minutes}
          onChoose={(length) => {
            chosenIn("length");
            chosenIn("minutes");
            last(length);
          }}
        />
        <OtherMinutes
          minutes={minutes}
          choice={choices.minutes}
          onEnter={(length) => {
            chosenIn("length");
            last(length);
          }}
        />
        <Another
          key={choices.length}
          alone="date"
          label={words.lastDay}
          value={dateOf(wallClockOf(closesAt, zone))}
          first={dateOf(clock)}
          rule={words.lastDayRule}
          onCommit={(entered) => {
            const closes = instantOf(
              { ...clock, ...dayOf(entered), hour: 23, minute: 59 },
              zone,
            );
            if (closes !== undefined) {
              chosenIn("minutes");
              onChange({ closesAt: closes });
            }
          }}
        />
      </Popover>
    ),
    reads: (
      <Popover look="blank" label={words.reads[settings.reads]}>
        <Options<CandidatesRead>
          options={READS.map((read) => ({
            value: read,
            label: words.reads[read],
          }))}
          isChosen={(read) => read === settings.reads}
          onChoose={(reads) => onChange({ reads })}
        />
      </Popover>
    ),
  };
  return (
    <div className="staff-sentence">
      {words.sentence.map((piece, index) => {
        if (typeof piece === "string") {
          // A blank holds the stop or the comma after it.
          return index === 0 ? piece : ` ${piece.replace(/^[,.] ?/, "")}`;
        }
        const next = words.sentence[index + 1];
        return (
          <Fragment key={index}>
            {" "}
            <span className="staff-blank">
              {blanks[piece.blank]}
              {typeof next === "string" ? /^[,.]/.exec(next)?.[0] : null}
            </span>
          </Fragment>
        );
      })}
    </div>
  );
}
