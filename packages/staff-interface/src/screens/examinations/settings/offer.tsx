/** What is offered to candidates, and how their responses are marked. */
import type { Resolution } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { errorAt } from "../../../api/refusal.tsx";
import { RadioGroup, Select, TextField } from "../../../components/index.ts";
import {
  ContextFields,
  useContextShown,
} from "../../../forms/attempt-context.tsx";
import { examinationsStrings } from "../../../locales/examinations/strings.ts";
import { useStrings } from "../../../locales/localization.tsx";
import { type FieldsProps, Fixed, SettingsGroup } from "./group.tsx";
import type { Settings } from "./settings.ts";

/** The scores two marks may give, in the order offered. */
const RESOLUTIONS: readonly Resolution[] = ["higher", "lower", "mean"];

/** The title, which is `usual` when the field is left empty. */
export function TitleField({
  settings,
  rules,
  refusal,
  onChange,
  usual = "",
}: FieldsProps & { readonly usual?: string }): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  return (
    <TextField
      label={words.title}
      {...(usual === "" ? {} : { description: words.usualTitle(usual) })}
      name="title"
      autoComplete="off"
      isRequired={usual === ""}
      value={settings.title}
      onChange={(title) => {
        onChange({ ...settings, title });
      }}
      {...errorAt(refusal, rules, "/title")}
    />
  );
}

/**
 * The version of the test, of which `latest` is the last, and how often a
 * candidate may take it.
 */
export function OfferFields({
  settings,
  rules,
  refusal,
  onChange,
  latest,
}: FieldsProps & { readonly latest: number }): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().examinations;
  return (
    <>
      {latest === 1 ? null : (
        <Select<string>
          label={words.testVersion}
          value={String(settings.version)}
          options={Array.from({ length: latest }, (_, index) => ({
            value: String(latest - index),
            label:
              index === 0
                ? strings.content.latestVersion(latest)
                : String(latest - index),
          }))}
          onChange={(version) => {
            onChange({ ...settings, version: Number(version) });
          }}
          {...errorAt(refusal, rules, "/test_version")}
        />
      )}
      <TextField
        label={words.attemptLimit}
        name="attempt_limit"
        inputMode="numeric"
        autoComplete="off"
        isRequired
        value={settings.attemptLimit}
        onChange={(attemptLimit) => {
          onChange({ ...settings, attemptLimit });
        }}
        {...errorAt(refusal, rules, "/attempt_limit")}
      />
    </>
  );
}

/**
 * Says that the examination loses its cohort scores, `count` of them, with
 * the test chosen in place of its own, and announces it as the test is
 * chosen.
 */
export function LostCohortScores({
  count,
}: {
  readonly count: number;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  return <p role="status">{count === 0 ? null : words.cohortLost(count)}</p>;
}

/** How the responses that a person marks are marked. */
export function MarkingFields({
  settings,
  rules,
  refusal,
  onChange,
}: FieldsProps): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const { marking } = settings;
  const change = (given: Partial<Settings["marking"]>) => {
    onChange({ ...settings, marking: { ...marking, ...given } });
  };
  return (
    <SettingsGroup title={words.marking}>
      <RadioGroup<string>
        label={words.markers}
        description={words.markersDescription}
        options={[
          { value: "1", label: words.oneMarker },
          { value: "2", label: words.twoMarkers },
        ]}
        value={String(marking.markers)}
        onChange={(markers) => {
          change({ markers: Number(markers) });
        }}
        {...errorAt(refusal, rules, "/marking/markers")}
      />
      {marking.markers === 1 ? null : (
        <>
          <TextField
            label={words.tolerance}
            description={words.toleranceDescription}
            name="tolerance"
            inputMode="decimal"
            autoComplete="off"
            isRequired
            value={marking.tolerance}
            onChange={(tolerance) => {
              change({ tolerance });
            }}
            {...errorAt(refusal, rules, "/marking/tolerance")}
          />
          <Select<Resolution | "">
            label={words.resolution}
            value={marking.resolution}
            options={[
              { value: "", label: words.chooseResolution },
              ...RESOLUTIONS.map((resolution) => ({
                value: resolution,
                label: words.resolutions[resolution],
              })),
            ]}
            onChange={(resolution) => {
              change({ resolution });
            }}
            {...errorAt(refusal, rules, "/marking/resolution")}
          />
        </>
      )}
    </SettingsGroup>
  );
}

/**
 * Which questions each candidate is given, which a draft alone changes: the
 * share of candidates who may be given one question, and, for whom
 * `listsLinking`, the questions shared on purpose with other examinations.
 */
export function FormsFields({
  settings,
  rules,
  refusal,
  onChange,
  isFixed = false,
  listsLinking = false,
}: FieldsProps & {
  readonly isFixed?: boolean;
  readonly listsLinking?: boolean;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  return (
    <SettingsGroup title={words.forms}>
      {isFixed ? (
        <Fixed reason={words.publishedFixed}>
          <p>
            {settings.exposureLimit === ""
              ? words.exposureUnlimitedFixed
              : words.exposureLimitFixed(Number(settings.exposureLimit))}
          </p>
          {listsLinking ? (
            <p>
              {settings.linkingItems === ""
                ? words.noLinkingItemsFixed
                : words.linkingItemsFixed(
                    settings.linkingItems.replaceAll(" ", ", "),
                  )}
            </p>
          ) : null}
        </Fixed>
      ) : (
        <>
          <TextField
            label={words.exposureLimit}
            description={words.exposureLimitDescription}
            name="exposure_limit_percent"
            inputMode="numeric"
            autoComplete="off"
            value={settings.exposureLimit}
            onChange={(exposureLimit) => {
              onChange({ ...settings, exposureLimit });
            }}
            {...errorAt(refusal, rules, "/exposure_limit_percent")}
          />
          {listsLinking ? (
            <TextField
              label={words.linkingItems}
              description={words.linkingItemsDescription}
              name="linking_items"
              autoComplete="off"
              value={settings.linkingItems}
              onChange={(linkingItems) => {
                onChange({ ...settings, linkingItems });
              }}
              {...errorAt(refusal, rules, "/linking_items")}
            />
          ) : null}
        </>
      )}
    </SettingsGroup>
  );
}

/**
 * What the items of the test read of where and for whom it is held, if they
 * read anything of it.
 */
export function SettingsContext({
  settings,
  rules,
  refusal,
  onChange,
  isDeclared,
}: FieldsProps & {
  /** Whether the test declares context variables. */
  readonly isDeclared: boolean;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const { variables, others } = settings.context;
  const isShown = useContextShown(
    isDeclared,
    variables.length > 0 || others.length > 0,
  );
  return isShown ? (
    <SettingsGroup title={words.context}>
      <p>{words.contextDescription}</p>
      <ContextFields
        context={settings.context}
        rules={rules}
        refusal={refusal}
        onChange={(context) => {
          onChange({ ...settings, context });
        }}
      />
    </SettingsGroup>
  ) : null;
}
