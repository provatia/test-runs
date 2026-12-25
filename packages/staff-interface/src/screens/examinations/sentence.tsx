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
  useMemo,
  useRef,
  useState,
} from "react";

import { useEvery, usePages } from "../../api/loading.ts";
import { ReadInPlace } from "../../api/reads.tsx";
import {
  instantOf,
  localTimeZone,
  Popover,
  type WallClock,
  wallClockOf,
} from "../../components/index.ts";
import {
  shownClock,
  shownDay,
  shownEnd,
  shownMinutes,
} from "../../language/time.ts";
import { SearchField } from "../../lists/search-field.tsx";
import { examinationsStrings } from "../../locales/examinations/strings.ts";
import { useLanguage } from "../../locales/localization.tsx";
import { DAY_MILLISECONDS, MINUTE_MILLISECONDS } from "../../time-units.ts";
import { READS, type Settings } from "./settings/settings.ts";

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

/** The date `clock` shows, as a date field has it. */
function dateOf({ year, month, day }: WallClock): string {
  return [year, month, day]
    .map((part) => String(part).padStart(2, "0"))
    .join("-");
}

/** The date `entered` in a date field. */
function dayOf(entered: string): Pick<WallClock, "year" | "month" | "day"> {
  const [year = 0, month = 0, day = 0] = entered.split("-").map(Number);
  return { year, month, day };
}

/** Who takes the examination. */
export type Takers = Group | "later";

/** A thing that may be chosen. */
interface Option<Value> {
  readonly value: Value;
  readonly label: string;
  /** What tells it from the others where some may come before it. */
  readonly id?: string;
}

/** The choice of one of `options`, in a popover. */
export function Options<Value>({
  options,
  isAwaitingOthers = false,
  isChosen,
  onChoose,
}: {
  readonly options: readonly Option<Value>[];
  /** Whether other options are awaited, and none of these is chosen. */
  readonly isAwaitingOthers?: boolean;
  readonly isChosen?: (value: Value) => boolean;
  readonly onChoose: (value: Value) => void;
}): ReactNode {
  return (
    <ul
      className="staff-options"
      aria-busy={isAwaitingOthers}
      data-stays-open={isAwaitingOthers ? true : undefined}
    >
      {options.map(({ value, label, id }, index) => (
        // By its place, the option that has the focus keeps it as the list
        // that is awaited comes.
        <li key={id ?? index}>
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
            {label}
          </button>
        </li>
      ))}
    </ul>
  );
}

/** A value another than those offered, entered as the browser has it. */
function Another({
  label,
  type,
  value,
  min,
  onEnter,
}: {
  readonly label: string;
  readonly type: "date" | "time" | "number";
  readonly value: string;
  /** The first date that may be entered. */
  readonly min?: string;
  readonly onEnter: (value: string) => void;
}): ReactNode {
  return (
    <label className="staff-another">
      {label}
      <input
        className="provatia-field-control"
        type={type}
        min={type === "number" ? 1 : min}
        defaultValue={value}
        onChange={(event) => {
          if (event.target.value !== "" && event.target.validity.valid) {
            onEnter(event.target.value);
          }
        }}
      />
    </label>
  );
}

/** The choice of a test of the item bank. */
export function TestChoice({
  onChoose,
}: {
  readonly onChoose: (test: Test) => void;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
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
          }))}
          isAwaitingOthers={tests.isOfEarlierList}
          onChoose={onChoose}
        />
      )}
    </>
  );
}

/** The choice of a group, or of one of the `others`, which stand after them. */
export function GroupChoice<Other = never>({
  others = [],
  onChoose,
}: {
  readonly others?: readonly Option<Other>[];
  readonly onChoose: (chosen: Group | Other) => void;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const {
    entries: groups,
    isRead,
    refusal,
    retry,
  } = useEvery<Group>("/v1/groups", { isAside: true });
  return (
    <>
      <ReadInPlace isAwaited={!isRead} refusal={refusal} onRetry={retry} />
      {isRead && refusal === undefined && groups.length === 0 ? (
        <p>{words.noGroup}</p>
      ) : null}
      <Options<Group | Other>
        options={[
          ...groups.map((group) => ({
            value: group,
            label: group.name,
            id: group.id,
          })),
          ...others,
        ]}
        onChoose={onChoose}
      />
    </>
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
  readonly onTakers: (takers: Takers) => void;
  readonly onChange: (settings: Partial<Settings>) => void;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const language = useLanguage();
  const zone = localTimeZone();
  const opensAt = settings.opensAt ?? "";
  const closesAt = settings.closesAt ?? "";
  const clock = wallClockOf(opensAt, zone);
  const minutes =
    (Date.parse(closesAt) - Date.parse(opensAt)) / MINUTE_MILLISECONDS;
  const days = useMemo(
    () =>
      Array.from({ length: DAYS }, (_, index) => {
        const { year, month, day } = wallClockOf(
          new Date(Date.now() + index * DAY_MILLISECONDS).toISOString(),
          zone,
        );
        return { year, month, day };
      }),
    [zone],
  );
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
              : takers.name
        }
      >
        <GroupChoice<"later">
          others={[{ value: "later", label: words.later, id: "later" }]}
          onChoose={onTakers}
        />
      </Popover>
    ),
    day: (
      <Popover look="blank" label={shownDay(opensAt, language, false)}>
        <Options
          options={days.map((day) => ({
            value: day,
            label: shownDay(at(day), language),
          }))}
          isChosen={({ month, day }) =>
            month === clock.month && day === clock.day
          }
          onChoose={open}
        />
        <Another
          label={words.anotherDay}
          type="date"
          value={dateOf(clock)}
          onEnter={(entered) => {
            open(dayOf(entered));
          }}
        />
      </Popover>
    ),
    time: (
      <Popover look="blank" label={shownClock(opensAt, language)}>
        <Options
          options={HOURS.map((hour) => ({
            value: hour,
            label: shownClock(at({ hour, minute: 0 }), language),
          }))}
          isChosen={(hour) => hour === clock.hour && clock.minute === 0}
          onChoose={(hour) => {
            open({ hour, minute: 0 });
          }}
        />
        <Another
          label={words.anotherTime}
          type="time"
          value={`${two(clock.hour)}:${two(clock.minute)}`}
          onEnter={(entered) => {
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
            ? words.openUntil(shownEnd(closesAt, language))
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
            last(length);
          }}
        />
        <Another
          label={words.anotherLength}
          type="number"
          value={String(minutes)}
          onEnter={(entered) => {
            last(Number(entered));
          }}
        />
        <Another
          label={words.lastDay}
          type="date"
          value={dateOf(wallClockOf(closesAt, zone))}
          min={dateOf(clock)}
          onEnter={(entered) => {
            const closes = instantOf(
              { ...clock, ...dayOf(entered), hour: 23, minute: 59 },
              zone,
            );
            if (closes !== undefined) {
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
          onChoose={(reads) => {
            onChange({ reads });
          }}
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
