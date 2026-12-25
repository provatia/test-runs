/**
 * What the publication of a draft fixes for good
 * (`docs/platform-api/examinations.md` "Changing an examination"), each
 * setting with its value, for a last look before Publish.
 */
import type { ExaminationInFull } from "@provatia/platform-client";
import type { ReactNode } from "react";

import {
  type ExaminationsStrings,
  examinationsStrings,
} from "../../../locales/examinations/strings.ts";
import { useStrings } from "../../../locales/localization.tsx";
import { Link } from "../../../navigation/routing.tsx";
import { NEW_SETTINGS, type Settings, settingsOf } from "./settings.ts";

/** `label` with its `value`, as one line of the list. */
function line(label: string, value: string): string {
  return `${label}: ${value}`;
}

/** What candidates see of their results, and when, of `settings`. */
function resultLines(
  { reads, released, solutions, mayCancel, scoreBoard }: Settings,
  words: ExaminationsStrings["examinations"],
): readonly (string | false)[] {
  return [
    reads !== "nothing" && line(words.released, words.releasedWhen[released]),
    reads === "score_responses_and_solutions" &&
      line(words.solutionsShown, words.solutionsWhen[solutions]),
    reads !== "nothing" && mayCancel && words.cancelling.offered,
    scoreBoard && words.boardOn,
  ];
}

/** Who marks the responses of `settings`, and how two marks make one. */
function markingLines(
  { marking: { markers, tolerance, resolution } }: Settings,
  words: ExaminationsStrings["examinations"],
): readonly (string | false)[] {
  return markers === 1
    ? [line(words.markers, words.oneMarker)]
    : [
        line(words.markers, words.twoMarkers),
        line(words.tolerance, tolerance),
        resolution !== "" &&
          line(words.resolution, words.resolutions[resolution]),
      ];
}

/** How candidates come in and answer, of `settings`, where it is unusual. */
function unusualLines(
  settings: Settings,
  words: ExaminationsStrings["examinations"],
): readonly (string | false)[] {
  const {
    breakMinutes,
    deviceCheck,
    exposureLimit,
    linkingItems,
    startCodeMinutes,
  } = settings;
  return [
    settings.safeExamBrowser && words.safeExamBrowserOn,
    startCodeMinutes !== "" && words.startCodeFixed(Number(startCodeMinutes)),
    deviceCheck !== "none" &&
      line(words.deviceCheck, words.deviceChecks[deviceCheck]),
    settings.endWaits && words.endWaitsFixed,
    settings.finalWhenChosen && words.finalWhenChosenFixed,
    settings.warningMinutes !== NEW_SETTINGS.warningMinutes &&
      words.warningMinutesFixed(Number(settings.warningMinutes)),
    breakMinutes !== "" && line(words.breakMinutes, breakMinutes),
    exposureLimit !== "" && words.exposureLimitFixed(Number(exposureLimit)),
    linkingItems !== "" &&
      words.linkingItemsFixed(linkingItems.replaceAll(" ", ", ")),
  ];
}

/** The settings of the draft `examination` that its publication fixes. */
export function FixedByPublication({
  examination,
}: {
  readonly examination: ExaminationInFull;
}): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().examinations;
  const settings = settingsOf(examination);
  const { test_title: title } = examination;
  const { version, attemptLimit, admittedBy } = settings;
  const lines = [
    title !== undefined &&
      line(
        words.test,
        version === 1
          ? title
          : `${title}, ${strings.content.versionNumber(version)}`,
      ),
    line(words.attemptLimit, attemptLimit),
    line(words.admission, words.admissions[admittedBy]),
    ...resultLines(settings, words),
    ...markingLines(settings, words),
    ...unusualLines(settings, words),
  ].filter((each) => each !== false);
  return (
    <>
      <p>{words.fixedByPublication}</p>
      <ul className="staff-values" aria-label={words.fixedByPublication}>
        {lines.map((each) => (
          <li key={each}>{each}</li>
        ))}
      </ul>
      <p>
        {words.usualOtherwise}{" "}
        <Link to={`/examinations/${examination.id}/settings`}>
          {words.changeSettings}
        </Link>
      </p>
    </>
  );
}
