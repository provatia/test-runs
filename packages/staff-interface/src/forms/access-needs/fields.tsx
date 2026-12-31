/** The fields of access needs, for a candidate and for every candidate. */
import type { Need, OtherNeeds } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { errorAt, type Refusal } from "../../api/refusal.tsx";
import {
  Checkbox,
  RadioGroup,
  Select,
  type SelectProps,
  TextField,
} from "../../components/index.ts";
import {
  signLanguageOptions,
  useLanguageOptions,
} from "../../language/languages.ts";
import { isNamed } from "../../language/named.ts";
import { useLanguage, useStrings } from "../../locales/localization.tsx";
import { accessNeedsStrings } from "../../locales/part-strings.ts";
import { Details } from "../form.tsx";
import {
  type EnteredNeeds,
  type EnteredSupport,
  type EnteredSupports,
  type EnteredTime,
  FIRST_SUPPORTS,
  INSTEAD,
  MORE_SUPPORTS,
  neededLanguage,
  needRules,
  type NeedSetting,
} from "./needs.ts";

/** What the fields of access needs show and change. */
interface NeedFieldsProps<Entered> {
  readonly value: Entered;
  readonly refusal: Refusal | undefined;
  /** The pointer of the needs in the request that states them. */
  readonly pointer: string;
  readonly onChange: (value: Entered) => void;
}

/** The supports that take a size, a zoom, or a language. */
const TAKING_SETTING: readonly Need[] = [
  "text-appearance",
  "magnification",
  "keyword-translation",
  "sign-language",
];

/** What a form says of the time, in the order shown. */
const TIMES: readonly EnteredTime[] = [
  "none",
  "quarter",
  "half",
  "double",
  "share",
  "minutes",
  "unlimited",
];

/** What each support that takes a setting begins with. */
const FIRST_SETTINGS: Partial<Record<Need, string>> = {
  "text-appearance": "18",
  magnification: "1.5",
};

/** The error of the field of a setting beneath `pointer`, if any. */
function useErrorOf(
  refusal: Refusal | undefined,
  pointer: string,
): (setting: NeedSetting) => { readonly errorMessage?: string } {
  const words = accessNeedsStrings.useStrings();
  const rules = needRules(refusal, pointer, words);
  return (setting) => {
    const place = Object.keys(rules).find((each) =>
      each.endsWith(`/${setting}`),
    );
    return place === undefined ? {} : errorAt(refusal, rules, place);
  };
}

/** What the field of a language shows and changes. */
type LanguageSelectProps = Pick<
  SelectProps<string>,
  "options" | "value" | "errorMessage" | "onChange"
>;

/** The field of a language, which none is chosen of at first. */
function LanguageSelect({
  options,
  value,
  ...select
}: LanguageSelectProps): ReactNode {
  const words = accessNeedsStrings.useStrings();
  return (
    <Select
      {...select}
      label={words.language}
      options={
        value === ""
          ? [{ value, label: words.chooseLanguage }, ...options]
          : options
      }
      value={value}
    />
  );
}

/** The field of the language that words are translated into. */
function TranslationLanguage(
  props: Omit<LanguageSelectProps, "options">,
): ReactNode {
  const shown = useLanguage();
  const options = useLanguageOptions(props.value === "" ? shown : props.value);
  return <LanguageSelect {...props} options={options} />;
}

/** The field of the setting that `support` takes, or nothing. */
function SettingField({
  support,
  value,
  refusal,
  pointer,
  onChange,
}: NeedFieldsProps<string> & { readonly support: Need }): ReactNode {
  const words = accessNeedsStrings.useStrings();
  const shown = useLanguage();
  const errorOf = useErrorOf(refusal, pointer);
  // Two supports take a language, and one chosen is not at fault.
  const languageError = value === "" ? errorOf("language") : {};
  switch (support) {
    case "text-appearance":
      return (
        <TextField
          label={words.fontSize}
          description={words.fontSizeDescription}
          inputMode="decimal"
          autoComplete="off"
          isRequired
          value={value}
          onChange={onChange}
          {...errorOf("font_size")}
        />
      );
    case "magnification":
      return (
        <TextField
          label={words.zoom}
          inputMode="decimal"
          autoComplete="off"
          isRequired
          value={value}
          onChange={onChange}
          {...errorOf("zoom")}
        />
      );
    case "keyword-translation":
      return (
        <TranslationLanguage
          value={value}
          onChange={onChange}
          {...languageError}
        />
      );
    case "sign-language":
      return (
        <LanguageSelect
          options={signLanguageOptions(words.signLanguages, shown)}
          value={value}
          onChange={onChange}
          {...languageError}
        />
      );
    default:
      return null;
  }
}

/**
 * The field of `support`, with what it takes once it is given. It takes no
 * choice while `instead` is given, which cannot stand beside it.
 */
function SupportField({
  support,
  instead,
  value,
  refusal,
  pointer,
  isStartAsked,
  onChange,
}: NeedFieldsProps<EnteredSupport | undefined> & {
  readonly support: Need;
  readonly instead: Need | undefined;
  readonly isStartAsked: boolean;
}): ReactNode {
  const words = accessNeedsStrings.useStrings();
  const named: { readonly label: string; readonly description?: string } =
    words.supports[support];
  return (
    <>
      <Checkbox
        {...named}
        {...(instead !== undefined && value === undefined
          ? {
              description: words.oneOfTwo(words.supports[instead].label),
              isDisabled: true,
            }
          : {})}
        isSelected={value !== undefined}
        onChange={(isGiven) => {
          onChange(
            isGiven
              ? {
                  isActive: isStartAsked,
                  setting: FIRST_SETTINGS[support] ?? "",
                }
              : undefined,
          );
        }}
      />
      {value === undefined ||
      (!isStartAsked && !TAKING_SETTING.includes(support)) ? null : (
        <div className="staff-support">
          <SettingField
            support={support}
            value={value.setting}
            refusal={refusal}
            pointer={pointer}
            onChange={(setting) => onChange({ ...value, setting })}
          />
          {isStartAsked ? (
            <RadioGroup
              label={words.start(named.label)}
              isLabelHidden
              isRow
              options={(["active", "offered"] as const).map((start) => ({
                value: start,
                label: words.starts[start],
              }))}
              value={value.isActive ? "active" : "offered"}
              onChange={(start) => {
                onChange({ ...value, isActive: start === "active" });
              }}
            />
          ) : null}
        </div>
      )}
    </>
  );
}

function without(supports: EnteredSupports, support: Need): EnteredSupports {
  return Object.fromEntries(
    Object.entries(supports).filter(([name]) => name !== support),
  );
}

/**
 * The fields of the supports, those given most often first and the others
 * one step away. Each is asked whether it is on from the start where
 * `isStartAsked`; elsewhere the candidate turns it on.
 */
export function SupportFields({
  value,
  refusal,
  pointer,
  isStartAsked = false,
  othersGiven = 0,
  onChange,
  children,
}: NeedFieldsProps<EnteredSupports> & {
  readonly isStartAsked?: boolean;
  /** How many of `children` hold something. */
  readonly othersGiven?: number;
  /** Fields that stand with the other supports. */
  readonly children?: ReactNode;
}): ReactNode {
  const words = accessNeedsStrings.useStrings();
  const given =
    othersGiven +
    MORE_SUPPORTS.filter((support) => value[support] !== undefined).length;
  const fieldOf = (support: Need) => {
    const other = INSTEAD[support];
    return (
      <SupportField
        key={support}
        support={support}
        instead={
          other !== undefined && value[other] !== undefined ? other : undefined
        }
        value={value[support]}
        refusal={refusal}
        pointer={pointer}
        isStartAsked={isStartAsked}
        onChange={(entered) => {
          onChange(
            entered === undefined
              ? without(value, support)
              : { ...value, [support]: entered },
          );
        }}
      />
    );
  };
  return (
    <>
      {FIRST_SUPPORTS.map(fieldOf)}
      <Details label={words.more(given)} refusal={refusal} isFilled={given > 0}>
        {MORE_SUPPORTS.map(fieldOf)}
        {children}
      </Details>
    </>
  );
}

/** The fields of the time a candidate has. */
function TimeFields({
  value,
  refusal,
  pointer,
  onChange,
}: NeedFieldsProps<EnteredNeeds>): ReactNode {
  const words = accessNeedsStrings.useStrings();
  const errorOf = useErrorOf(refusal, pointer);
  return (
    <>
      <Select<EnteredTime>
        label={words.time}
        description={words.timeDescription}
        options={TIMES.map((time) => ({
          value: time,
          label: words.times[time],
        }))}
        value={value.time}
        onChange={(time) => onChange({ ...value, time })}
      />
      {value.time === "share" ? (
        <TextField
          label={words.share}
          description={words.shareDescription}
          inputMode="decimal"
          autoComplete="off"
          isRequired
          value={value.percent}
          onChange={(percent) => onChange({ ...value, percent })}
          {...errorOf("multiplier")}
        />
      ) : null}
      {value.time === "minutes" ? (
        <TextField
          label={words.minutes}
          inputMode="numeric"
          autoComplete="off"
          isRequired
          value={value.minutes}
          onChange={(minutes) => onChange({ ...value, minutes })}
          {...errorOf("minutes")}
        />
      ) : null}
      <Checkbox
        label={words.breaks}
        description={words.breaksDescription}
        isSelected={value.breaks}
        onChange={(breaks) => onChange({ ...value, breaks })}
      />
    </>
  );
}

/** The fields of what one candidate needs. */
export function NeedFields(props: NeedFieldsProps<EnteredNeeds>): ReactNode {
  const { value, refusal, pointer, onChange } = props;
  const words = accessNeedsStrings.useStrings();
  const shown = useLanguage();
  const { languages } = useStrings();
  const named = new Map([["", words.ownChoice], ...Object.entries(languages)]);
  if (!named.has(value.interfaceLanguages)) {
    named.set(
      value.interfaceLanguages,
      value.interfaceLanguages
        .split(" ")
        .map((tag) => neededLanguage(tag, words, shown))
        .join(", "),
    );
  }
  return (
    <>
      <TimeFields {...props} />
      <SupportFields
        value={value.supports}
        refusal={refusal}
        pointer={pointer}
        isStartAsked
        othersGiven={value.interfaceLanguages === "" ? 0 : 1}
        onChange={(supports) => onChange({ ...value, supports })}
      >
        <Select
          label={words.interfaceLanguage}
          description={words.interfaceLanguageDescription}
          options={[...named].map(([tags, label]) => ({ value: tags, label }))}
          value={value.interfaceLanguages}
          onChange={(interfaceLanguages) => {
            onChange({ ...value, interfaceLanguages });
          }}
        />
      </SupportFields>
    </>
  );
}

/** What a PNP document states besides the needs, and that it is kept. */
export function OtherNeedsNote({ stated, prohibited }: OtherNeeds): ReactNode {
  const words = accessNeedsStrings.useStrings();
  const listed = (names: readonly string[]) =>
    names.map((name, index) => (
      <span key={name}>
        {index === 0 ? " " : ", "}
        {isNamed(words.supports, name) ? (
          words.supports[name].label
        ) : (
          <code lang="en">{name}</code>
        )}
      </span>
    ));
  return stated.length + prohibited.length === 0 ? null : (
    <p>
      {stated.length === 0 ? null : (
        <>
          {words.alsoStated}
          {listed(stated)}.{" "}
        </>
      )}
      {prohibited.length === 0 ? null : (
        <>
          {words.alsoProhibited}
          {listed(prohibited)}.{" "}
        </>
      )}
      {words.kept}
    </p>
  );
}
