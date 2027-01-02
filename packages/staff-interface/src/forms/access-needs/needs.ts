/**
 * Access needs as a form holds them, for a candidate record and for the
 * supports an examination offers: read from what the API gives, stated as it
 * takes them, and said in one line.
 */
import type { AccessNeeds, Need, SupportNeed } from "@provatia/platform-client";

import type { FieldRules, Refusal } from "../../api/refusal.tsx";
import {
  enteredDecimal,
  enteredNumber,
  writtenDecimal,
} from "../../language/entered-number.ts";
import { languageName } from "../../language/languages.ts";
import { sentenceCase } from "../../language/sentence-case.ts";
import type { Language } from "../../locales/locale.ts";
import type { AccessNeedsStrings } from "../../locales/part-strings.ts";

/** The supports a form shows first; the others stand one step away. */
export const FIRST_SUPPORTS: readonly Need[] = [
  "text-appearance",
  "high-contrast",
  "spoken",
  "screen-reader",
];

export const MORE_SUPPORTS: readonly Need[] = [
  "magnification",
  "invert-display-polarity",
  "line-reader",
  "layout-single-column",
  "answer-masking",
  "spell-checker-on-screen",
  "note-taking-on-screen",
  "glossary-on-screen",
  "keyword-translation",
  "captions",
  "transcript",
  "sign-language",
];

/** The supports of which a PNP document states one, by the other of the two. */
export const INSTEAD: Readonly<Partial<Record<Need, Need>>> = {
  spoken: "screen-reader",
  "screen-reader": "spoken",
};

export interface EnteredSupport {
  readonly isActive: boolean;
  /** Its size, zoom, or language, empty for a support that takes none. */
  readonly setting: string;
}

export type EnteredSupports = Readonly<Partial<Record<Need, EnteredSupport>>>;

/** The shares of more time a form gives by name, by what they multiply by. */
const SHARES = { quarter: 1.25, half: 1.5, double: 2 } as const;

export type EnteredTime =
  "none" | keyof typeof SHARES | "share" | "minutes" | "unlimited";

export interface EnteredNeeds {
  readonly time: EnteredTime;
  /** The per cent of more time of `share`. */
  readonly percent: string;
  /** The minutes of `minutes`. */
  readonly minutes: string;
  readonly breaks: boolean;
  /** The languages of the interface, by their tags, separated by spaces. */
  readonly interfaceLanguages: string;
  readonly supports: EnteredSupports;
}

/** The setting of a support, which its form shows in a field. */
function settingOf({ font_size, zoom, language }: SupportNeed): string {
  return writtenDecimal(font_size ?? zoom ?? language);
}

/** The supports `needs` as a form holds them, on from the start or not. */
export function enteredSupports(
  needs: readonly SupportNeed[],
  isActive = false,
): EnteredSupports {
  return Object.fromEntries(
    needs.map((need) => [need.support, { isActive, setting: settingOf(need) }]),
  );
}

/** The share of more time that multiplying by `multiplier` gives by name. */
function shareOf(multiplier: number): keyof typeof SHARES | undefined {
  return (["quarter", "half", "double"] as const).find(
    (share) => SHARES[share] === multiplier,
  );
}

/** `number` without the last digits, which binary arithmetic makes inexact. */
function inDecimal(number: number): number {
  return Number(number.toPrecision(12));
}

/** The per cent of more time that multiplying by `multiplier` gives. */
function percentOf(multiplier: number): number {
  return inDecimal((multiplier - 1) * 100);
}

/** The needs `needs` as a form holds them. */
export function enteredNeeds({
  more_time,
  breaks,
  interface_languages,
  active,
  offered,
}: AccessNeeds): EnteredNeeds {
  return {
    time:
      more_time === undefined
        ? "none"
        : more_time.kind === "multiplier"
          ? (shareOf(more_time.multiplier) ?? "share")
          : more_time.kind,
    percent:
      more_time?.kind === "multiplier"
        ? writtenDecimal(percentOf(more_time.multiplier))
        : "",
    minutes: more_time?.kind === "minutes" ? String(more_time.minutes) : "",
    breaks,
    interfaceLanguages: interface_languages.join(" "),
    supports: { ...enteredSupports(offered), ...enteredSupports(active, true) },
  };
}

/** The setting of `support` as the API takes it, one at fault as entered. */
function statedSetting(support: Need, setting: string): object {
  switch (support) {
    case "text-appearance":
      return { font_size: enteredDecimal(setting) };
    case "magnification":
      return { zoom: enteredDecimal(setting) };
    case "keyword-translation":
    case "sign-language":
      return { language: setting };
    default:
      return {};
  }
}

/** The supports of `supports` as the API takes them, in the form's order. */
export function statedSupports(
  supports: EnteredSupports,
  isActive = false,
): readonly object[] {
  return [...FIRST_SUPPORTS, ...MORE_SUPPORTS].flatMap((support) => {
    const entered = supports[support];
    return entered?.isActive === isActive
      ? [{ support, ...statedSetting(support, entered.setting) }]
      : [];
  });
}

/** The time of `entered` as the API takes it, `undefined` for none. */
function statedTime({
  time,
  percent,
  minutes,
}: EnteredNeeds): object | undefined {
  switch (time) {
    case "none":
      return undefined;
    case "share": {
      const more = enteredDecimal(percent);
      return {
        kind: "multiplier",
        multiplier: typeof more === "number" ? inDecimal(1 + more / 100) : more,
      };
    }
    case "minutes":
      return { kind: time, minutes: enteredNumber(minutes) };
    case "unlimited":
      return { kind: time };
    default:
      return { kind: "multiplier", multiplier: SHARES[time] };
  }
}

/** The needs `entered` as the API takes them. */
export function statedNeeds(entered: EnteredNeeds): object {
  return {
    more_time: statedTime(entered),
    breaks: entered.breaks,
    interface_languages: entered.interfaceLanguages
      .split(" ")
      .filter((language) => language !== ""),
    active: statedSupports(entered.supports, true),
    offered: statedSupports(entered.supports),
  };
}

/** The settings of the needs, each stated by one member of a request. */
export type NeedSetting =
  "multiplier" | "minutes" | "font_size" | "zoom" | "language";

/**
 * The rules of the needs that `refusal` names beneath `pointer`, by its
 * pointers to them, which count the supports sent.
 */
export function needRules(
  refusal: Refusal | undefined,
  pointer: string,
  words: AccessNeedsStrings,
): FieldRules {
  const rules: Readonly<Record<NeedSetting, string>> = {
    multiplier: words.shareRule,
    minutes: words.minutesRule,
    font_size: words.aboveZeroRule,
    zoom: words.aboveZeroRule,
    language: words.languageRule,
  };
  return Object.fromEntries(
    (refusal?.problem?.errors ?? []).flatMap((entry) => {
      if (!("field" in entry) || !entry.field.startsWith(`${pointer}/`)) {
        return [];
      }
      const setting = entry.field.split("/").at(-1) ?? "";
      return Object.hasOwn(rules, setting)
        ? [[entry.field, rules[setting as NeedSetting]]]
        : [];
    }),
  );
}

/** The name of the language `tag`, a sign language among them. */
export function neededLanguage(
  tag: string,
  { signLanguages }: AccessNeedsStrings,
  shown: Language,
): string {
  return (
    signLanguages.find(([code]) => code === tag)?.[1] ??
    languageName(tag, shown)
  );
}

/** The phrase of `need`: its name with a small letter, and its language. */
function phraseOf(
  { support, language }: SupportNeed,
  words: AccessNeedsStrings,
  shown: Language,
): string {
  const { label } = words.supports[support];
  const phrase = `${label.charAt(0).toLocaleLowerCase(shown)}${label.slice(1)}`;
  return language === undefined
    ? phrase
    : words.phrases.inLanguage(phrase, neededLanguage(language, words, shown));
}

/** The supports `needs`, by their names in `shown`. */
export function saidSupports(
  needs: readonly SupportNeed[],
  words: AccessNeedsStrings,
  shown: Language,
): string {
  return needs.map((need) => phraseOf(need, words, shown)).join(", ");
}

/** The time that `needs` give, or `undefined` where they give none. */
export function saidTime(
  { more_time: time }: AccessNeeds,
  { phrases }: AccessNeedsStrings,
  shown: Language,
): string | undefined {
  switch (time?.kind) {
    case undefined:
      return undefined;
    case "unlimited":
      return phrases.unlimited;
    case "minutes":
      return phrases.minutes(time.minutes);
    case "multiplier": {
      const share = shareOf(time.multiplier);
      return share === undefined
        ? phrases.share(percentOf(time.multiplier).toLocaleString(shown))
        : phrases[share];
    }
  }
}

/** The needs `needs` in one line, or `undefined` where none is stated. */
export function saidNeeds(
  needs: AccessNeeds,
  words: AccessNeedsStrings,
  shown: Language,
): string | undefined {
  const { phrases } = words;
  const said = [
    saidTime(needs, words, shown),
    needs.breaks ? phrases.breaks : undefined,
    needs.active.length === 0
      ? undefined
      : saidSupports(needs.active, words, shown),
    needs.interface_languages.length === 0
      ? undefined
      : phrases.interfaceLanguage(
          needs.interface_languages
            .map((tag) => neededLanguage(tag, words, shown))
            .join(", "),
        ),
    needs.offered.length === 0
      ? undefined
      : phrases.mayTurnOn(saidSupports(needs.offered, words, shown)),
  ].filter((phrase) => phrase !== undefined);
  return said.length === 0 ? undefined : sentenceCase(said.join(", "), shown);
}
