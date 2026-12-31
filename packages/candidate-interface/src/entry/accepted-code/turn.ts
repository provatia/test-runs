/**
 * What the entry page says of a turn that is still to come, and the hours that
 * the pages of a candidate show.
 */
import { whenShownAfter } from "@provatia/platform-client";
import { timeZoneName } from "@provatia/player-components/time-zone";
import { html, type TemplateResult } from "lit";

import type { FirstStrings, Language, Locale } from "../../locales/locale.ts";
import type { ToldTurn } from "../pages.ts";
import { platformNow } from "../platform-clock.ts";
import type { TurnRefusal } from "../views.ts";
import { askTime } from "./ask-time.ts";

const MINUTE_MILLISECONDS = 60_000;

/**
 * How far the device's clock may be from where a timer has it before it is
 * taken to have been set, or the device to have slept. Chosen, not measured.
 */
const SLACK_MILLISECONDS = 5_000;

/**
 * `instant` on the clock of the browser, as `language` writes it, and today
 * without its date.
 */
export function shownHour(instant: string, language: Language): string {
  const at = new Date(instant);
  return at.toLocaleString(language, {
    dateStyle:
      at.toDateString() === new Date(platformNow()).toDateString()
        ? undefined
        : "medium",
    timeStyle: "short",
    hourCycle: "h23",
  });
}

/** `instant` as {@link shownHour} writes it, with its time zone. */
export function shownSoon(instant: string, language: Language): string {
  return `${shownHour(instant, language)} ${timeZoneName(language)}`;
}

/** The units that a wait is told in, in minutes, the longest first. */
const UNITS = [
  ["day", 1440],
  ["hour", 60],
  ["minute", 1],
] as const;

/**
 * How long `minutes` are, in the longest unit they hold and the next, such as
 * "in 1 hour 35 minutes", or "now".
 */
export function shownWait(minutes: number, language: Language): string {
  for (const [index, [unit, length]] of UNITS.entries()) {
    if (minutes >= length) {
      const wait = new Intl.RelativeTimeFormat(language).format(
        Math.floor(minutes / length),
        unit,
      );
      const [next, nextLength = 1] = UNITS[index + 1] ?? [];
      const rest = Math.floor((minutes % length) / nextLength);
      return next === undefined || rest === 0
        ? wait
        : `${wait} ${rest.toLocaleString(language, { style: "unit", unit: next, unitDisplay: "long" })}`;
    }
  }
  return new Intl.RelativeTimeFormat(language, { numeric: "auto" }).format(
    0,
    "second",
  );
}

/**
 * A line that says how long it is until the turn that begins at `instant`,
 * which holds on a computer whose time zone is not that of the room. It is
 * written anew each minute while it is in the page, and stands in no status,
 * which would have a screen reader say it each time. Once the clock of the
 * device was set meanwhile, or the device slept, it stays as it is until the
 * platform has told its time.
 */
function turnAhead(
  instant: string,
  { language, strings: { entry } }: Locale<FirstStrings>,
): HTMLElement {
  const line = document.createElement("p");
  line.id = "ahead";
  const write = (isTimeKnown: boolean) => {
    const left = Math.max(0, Date.parse(instant) - platformNow());
    if (isTimeKnown) {
      line.textContent = entry.begins(
        shownWait(Math.ceil(left / MINUTE_MILLISECONDS), language),
      );
      if (left === 0) {
        return;
      }
    }
    const wait = left % MINUTE_MILLISECONDS || MINUTE_MILLISECONDS;
    const dueAt = Date.now() + wait;
    whenShownAfter(wait, () => {
      if (!line.isConnected) {
        return;
      }
      if (isTimeKnown && Math.abs(Date.now() - dueAt) < SLACK_MILLISECONDS) {
        write(true);
      } else {
        void askTime().then(write);
      }
    });
  };
  write(true);
  return line;
}

/**
 * Says that the candidate was moved to the examination `title`, which opens at
 * `opensAt`, and whom to ask for its code.
 */
export function toldMove(
  title: string,
  opensAt: string,
  { language, strings: { entry } }: Locale<FirstStrings>,
): TemplateResult {
  return html`${entry.moved(shownSoon(opensAt, language))}
    <span lang="">${title}</span>`;
}

/** Tells of the turn that `refusal` names, in `locale`. */
export function tellTurn(
  refusal: TurnRefusal,
  locale: Locale<FirstStrings>,
): ToldTurn {
  const {
    language,
    strings: { entry },
  } = locale;
  const { opensAt } = refusal;
  return {
    told:
      refusal.reason === "moved"
        ? toldMove(refusal.title, opensAt, locale)
        : entry.notOpen(shownSoon(opensAt, language), refusal.room),
    ahead: turnAhead(opensAt, locale),
  };
}
