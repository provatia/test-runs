/** How candidates are let in, and in which browser. */
import type { Admission, DeviceCheck } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { errorAt } from "../../../api/refusal.tsx";
import {
  Checkbox,
  CopyField,
  RadioGroup,
  TextField,
} from "../../../components/index.ts";
import { FileButton } from "../../../forms/file-button.tsx";
import { examinationsStrings } from "../../../locales/examinations/strings.ts";
import { useStrings } from "../../../locales/localization.tsx";
import { QuitPassword } from "../quit-password.tsx";
import { type FieldsProps, Fixed, SettingsGroup } from "./group.tsx";
import type { Settings } from "./settings.ts";

/**
 * Whether the examination is taken in Safe Exam Browser, which a draft
 * alone changes, and the Browser Exam Keys of the versions its candidates
 * run, which change until the close; once published, its Config Key and its
 * configuration, which staff open the browser with on each computer
 * (`specs/platform/safe-exam-browser`).
 */
export function SafeExamBrowserField({
  settings,
  rules,
  refusal,
  onChange,
  isFixed = false,
  saved,
}: FieldsProps & {
  readonly isFixed?: boolean;
  /**
   * The examination, once saved as taken in Safe Exam Browser, whose
   * configuration staff save, its Config Key once published, and whether
   * the staff member reads its quit password.
   */
  readonly saved?: {
    readonly id: string;
    readonly configKey?: string;
    readonly showsQuitPassword: boolean;
  };
}): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().examinations;
  return (
    <SettingsGroup title={words.safeExamBrowser}>
      {isFixed ? (
        <Fixed reason={words.publishedFixed}>
          <p>
            {settings.safeExamBrowser
              ? words.safeExamBrowserOn
              : words.safeExamBrowserOff}
          </p>
        </Fixed>
      ) : (
        <Checkbox
          label={words.inSafeExamBrowser}
          description={words.safeExamBrowserWarning}
          isSelected={settings.safeExamBrowser}
          onChange={(safeExamBrowser) => {
            onChange({ ...settings, safeExamBrowser });
          }}
          {...errorAt(refusal, rules, "/safe_exam_browser")}
        />
      )}
      {settings.safeExamBrowser ? (
        <TextField
          label={words.browserExamKeys}
          description={words.browserExamKeysDescription}
          lines={3}
          autoComplete="off"
          value={settings.browserExamKeys}
          onChange={(browserExamKeys) => {
            onChange({ ...settings, browserExamKeys });
          }}
          {...errorAt(refusal, rules, "/browser_exam_keys")}
        />
      ) : null}
      {saved === undefined ? null : (
        <>
          {saved.configKey === undefined ? null : (
            <CopyField
              label={words.configKey}
              value={saved.configKey}
              copyLabel={strings.handover.copyKey}
              copiedText={strings.handover.copied}
              notCopiedText={strings.handover.notCopied}
            />
          )}
          <p>{words.configurationServed}</p>
          <FileButton
            label={words.saveConfiguration}
            path={`/v1/examinations/${saved.id}/safe-exam-browser-configuration`}
            name="examination.seb"
          />
          {saved.showsQuitPassword ? <QuitPassword id={saved.id} /> : null}
        </>
      )}
    </SettingsGroup>
  );
}

/** The ways of admission, in the order offered. */
const ADMISSIONS: readonly Admission[] = ["invigilator", "automatic"];

/** The device checks, in the order offered. */
const DEVICE_CHECKS: readonly DeviceCheck[] = [
  "none",
  "sound",
  "sound_and_microphone",
];

/** Who lets the candidates in, and what they check, as published. */
function AdmissionFixed({
  settings,
}: {
  readonly settings: Settings;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  return (
    <Fixed reason={words.publishedFixed}>
      <p>{words.admissionFixed(words.admissions[settings.admittedBy])}</p>
      <p>
        {settings.startCodeMinutes === ""
          ? words.noStartCodeFixed
          : words.startCodeFixed(Number(settings.startCodeMinutes))}
      </p>
      <p>{words.deviceCheckFixed(words.deviceChecks[settings.deviceCheck])}</p>
    </Fixed>
  );
}

/** The choice of who lets the candidates in, and of what they check. */
function AdmissionChoices({
  settings,
  rules,
  refusal,
  onChange,
}: FieldsProps): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  return (
    <>
      <RadioGroup<Admission>
        label={words.admission}
        options={ADMISSIONS.map((admission) => ({
          value: admission,
          label: words.admissions[admission],
        }))}
        value={settings.admittedBy}
        onChange={(admission) => {
          onChange({ ...settings, admittedBy: admission });
        }}
        {...errorAt(refusal, rules, "/admitted_by")}
      />
      <TextField
        label={words.startCodeMinutes}
        description={words.startCodeMinutesDescription}
        name="start_code_minutes"
        inputMode="numeric"
        autoComplete="off"
        value={settings.startCodeMinutes}
        onChange={(startCodeMinutes) => {
          onChange({ ...settings, startCodeMinutes });
        }}
        {...errorAt(refusal, rules, "/start_code_minutes")}
      />
      <RadioGroup<DeviceCheck>
        label={words.deviceCheck}
        options={DEVICE_CHECKS.map((check) => ({
          value: check,
          label: words.deviceChecks[check],
        }))}
        value={settings.deviceCheck}
        onChange={(deviceCheck) => {
          onChange({ ...settings, deviceCheck });
        }}
        {...errorAt(refusal, rules, "/device_check")}
      />
    </>
  );
}

/**
 * Who lets the candidates in, with the start code, and what they check
 * before Start, which a draft alone changes; a published examination says
 * what each is and why it stays.
 */
export function AdmissionField({
  isFixed = false,
  ...fields
}: FieldsProps & { readonly isFixed?: boolean }): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  return (
    <SettingsGroup title={words.admissionGroup}>
      {isFixed ? (
        <AdmissionFixed settings={fields.settings} />
      ) : (
        <AdmissionChoices {...fields} />
      )}
    </SettingsGroup>
  );
}
