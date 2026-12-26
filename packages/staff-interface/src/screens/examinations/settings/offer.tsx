/** What is offered to candidates, and how their responses are marked. */
import type { Resolution } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { errorAt } from "../../../api/refusal.tsx";
import { RadioGroup, Select, TextField } from "../../../components/index.ts";
import { useStrings } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { type FieldsProps, SettingsGroup } from "./group.tsx";
import type { Settings } from "./settings.ts";

/** The scores two marks may give, in the order offered. */
const RESOLUTIONS: readonly Resolution[] = ["higher", "mean"];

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
      onChange={(title) => onChange({ ...settings, title })}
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
        onChange={(attemptLimit) => onChange({ ...settings, attemptLimit })}
        {...errorAt(refusal, rules, "/attempt_limit")}
      />
    </>
  );
}

/**
 * Says what an examination of the settings `before` loses with `test` in place
 * of its own, and announces it as the test is chosen.
 */
export function LostWithTest({
  before,
  test,
}: {
  readonly before: Settings;
  readonly test: string;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const { cohortScores, contextValues } = before;
  return (
    <p role="status">
      {test === before.test
        ? null
        : [
            ...(cohortScores.length === 0
              ? []
              : [words.cohortLost(cohortScores.length)]),
            ...(Object.keys(contextValues).length === 0
              ? []
              : [words.contextLost]),
          ].join(" ")}
    </p>
  );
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
        onChange={(markers) => change({ markers: Number(markers) })}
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
            onChange={(tolerance) => change({ tolerance })}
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
            onChange={(resolution) => change({ resolution })}
            {...errorAt(refusal, rules, "/marking/resolution")}
          />
        </>
      )}
    </SettingsGroup>
  );
}
