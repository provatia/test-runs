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
import { useStrings } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { QuitPassword } from "../quit-password.tsx";
import { type FieldsProps, SettingsGroup } from "./group.tsx";
import { EACH_KEY, KEYS } from "./rules.ts";
import { keysOf } from "./settings.ts";

/**
 * Whether the examination is taken in Safe Exam Browser, unless that
 * `isFixed`; once that is saved, its configuration, and the Browser Exam Keys
 * that the versions its candidates run compute from it; and once published,
 * its Config Key (`specs/platform/safe-exam-browser`).
 */
export function SafeExamBrowserField({
  settings,
  rules,
  refusal,
  onChange,
  isFixed,
  saved,
}: FieldsProps & {
  readonly isFixed: boolean;
  /**
   * The examination, once saved as taken in Safe Exam Browser, whose
   * configuration staff save, its Config Key once published, and whether
   * the staff member reads its quit password.
   */
  readonly saved?: {
    readonly id: string;
    readonly configKey?: string;
    /** The Browser Exam Keys that its candidates enter by, once published. */
    readonly keysInUse: readonly string[];
    readonly showsQuitPassword: boolean;
  };
}): ReactNode {
  const strings = useStrings();
  const { examinations: words, quitPassword } =
    examinationsStrings.useStrings();
  // One field holds all of the keys, and the API names each.
  const refused = [KEYS, ...EACH_KEY]
    .map((pointer) => errorAt(refusal, rules, pointer))
    .find(({ errorMessage }) => errorMessage !== undefined);
  const listed = keysOf(settings.browserExamKeys.toLowerCase());
  return (
    <SettingsGroup title={words.safeExamBrowser}>
      {isFixed ? null : (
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
      {settings.safeExamBrowser && saved === undefined ? (
        <p>{words.browserExamKeysLater}</p>
      ) : settings.safeExamBrowser ? (
        <TextField
          label={words.browserExamKeys}
          description={words.browserExamKeysDescription}
          lines={3}
          autoComplete="off"
          value={settings.browserExamKeys}
          onChange={(browserExamKeys) => {
            onChange({ ...settings, browserExamKeys });
          }}
          {...refused}
        />
      ) : null}
      {saved === undefined ? null : (
        <>
          <p role="status">
            {saved.keysInUse.every((key) => listed.includes(key))
              ? null
              : words.browserExamKeyTakenOut}
          </p>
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
            rules={{
              configuration_not_served: words.configurationRule,
              no_quit_password: quitPassword.lost,
            }}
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

/** Who lets the candidates in, with the start code, and what they check. */
export function AdmissionFields({
  settings,
  rules,
  refusal,
  onChange,
}: FieldsProps): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  return (
    <SettingsGroup title={words.admissionGroup}>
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
        onChange={(deviceCheck) => onChange({ ...settings, deviceCheck })}
        {...errorAt(refusal, rules, "/device_check")}
      />
    </SettingsGroup>
  );
}
