/**
 * The settings of an examination that no longer change, each with its value:
 * those that its publication fixes (`docs/platform-api/examinations.md`
 * "Changing an examination"), named before it for a last look, and beside the
 * fields of the others from then on, with those that its close fixes.
 */
import type { ExaminationInFull, Test } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { saidSupports } from "../../../forms/access-needs/needs.ts";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import {
  accessNeedsStrings,
  type ExaminationsStrings,
  examinationsStrings,
} from "../../../locales/part-strings.ts";
import { Link } from "../../../navigation/routing.tsx";
import { shownTime, shownWindow } from "../../../time/shown.ts";
import { NoSolutions } from "./results.tsx";
import {
  isEndless,
  NEW_SETTINGS,
  type Settings,
  settingsOf,
} from "./settings.ts";

/** What is said of a setting, or that nothing is. */
type Said = string | false;

/** `label` with its `value`, as one line of a list. */
function line(label: string, value: string): string {
  return `${label}: ${value}`;
}

/**
 * What `settings` hold that a publication fixes, but for the test and the score
 * board: what is as usual only where `isWhole`, when candidates see the
 * solutions unless `test` shows none, and whether a time ends it before every
 * question is answered.
 */
function fixedByPublication(
  settings: Settings,
  test: Test | undefined,
  words: ExaminationsStrings["examinations"],
  isWhole = false,
): readonly Said[] {
  const { breakMinutes, deviceCheck, reads, startCodeMinutes } = settings;
  const { markers, tolerance, resolution } = settings.marking;
  const isRead = reads !== "nothing";
  const either = (isUnusual: boolean, unusual: string, usual: string) =>
    isUnusual ? unusual : isWhole && usual;
  return [
    line(words.attemptLimit, settings.attemptLimit),
    line(words.admission, words.admissions[settings.admittedBy]),
    isRead && line(words.released, words.releasedWhen[settings.released]),
    reads === "score_responses_and_solutions" &&
      test?.shows_solutions !== false &&
      line(words.solutionsShown, words.solutionsWhen[settings.solutions]),
    isRead &&
      either(
        settings.mayCancel,
        words.cancelling.offered,
        words.cancelling.notOffered,
      ),
    line(words.markers, markers === 1 ? words.oneMarker : words.twoMarkers),
    markers > 1 && line(words.tolerance, tolerance),
    resolution !== "" && line(words.resolution, words.resolutions[resolution]),
    either(
      settings.safeExamBrowser,
      words.safeExamBrowserOn,
      words.safeExamBrowserOff,
    ),
    either(
      startCodeMinutes !== "",
      words.startCodeFixed(Number(startCodeMinutes)),
      words.noStartCodeFixed,
    ),
    (isWhole || deviceCheck !== "none") &&
      line(words.deviceCheck, words.deviceChecks[deviceCheck]),
    either(
      settings.endWaits,
      words.endWaitsFixed(isEndless(settings, test)),
      words.endFreeFixed,
    ),
    settings.finalWhenChosen && words.finalWhenChosenFixed,
    (isWhole || settings.warningMinutes !== NEW_SETTINGS.warningMinutes) &&
      words.warningMinutesFixed(Number(settings.warningMinutes)),
    either(
      breakMinutes !== "",
      words.breaksLimited(breakMinutes),
      words.breaksUnlimited,
    ),
  ];
}

/** The list of what is `said`. */
function Values({
  label,
  said,
}: {
  readonly label: string;
  readonly said: readonly Said[];
}): ReactNode {
  return (
    <ul className="staff-values" aria-label={label}>
      {said
        .filter((each) => each !== false)
        .map((each) => (
          <li key={each}>{each}</li>
        ))}
    </ul>
  );
}

/** The settings of the draft `examination`, of `test`, that its publication fixes. */
export function FixedByPublication({
  examination,
  test,
}: {
  readonly examination: ExaminationInFull;
  readonly test: Test | undefined;
}): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().examinations;
  const settings = settingsOf(examination);
  const { version, scoreBoard } = settings;
  const { test_title: title } = examination;
  return (
    <>
      <p>{words.fixedByPublication}</p>
      <Values
        label={words.fixedByPublication}
        said={[
          title !== undefined &&
            line(
              words.test,
              version === 1
                ? title
                : `${title}, ${strings.content.versionNumber(version)}`,
            ),
          ...fixedByPublication(settings, test, words),
          scoreBoard && words.boardOn,
        ]}
      />
      <NoSolutions settings={settings} offered={test} isDraft />
      <p>
        {words.usualOtherwise}{" "}
        <Link to={`/examinations/${examination.id}/settings`}>
          {words.changeSettings}
        </Link>
      </p>
    </>
  );
}

/**
 * The settings of `examination`, of `test`, that no longer change once it is
 * published, and once it is closed.
 */
export function FixedSettings({
  examination,
  test,
}: {
  readonly examination: ExaminationInFull;
  readonly test: Test | undefined;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const needs = accessNeedsStrings.useStrings();
  const language = useLanguage();
  const { state, ends_at: end, offered_needs: offered } = examination;
  if (state === "draft") {
    return null;
  }
  const { part_schedule: schedule, browser_exam_keys: keys } = examination;
  const titleOf = (part: string) =>
    test?.parts.find(({ identifier }) => identifier === part)?.title ?? part;
  const label = words.fixedSince[state];
  return (
    <section className="staff-section">
      <h2>{label}</h2>
      <Values
        label={label}
        said={[
          ...(state === "published"
            ? []
            : [
                line(words.opensAt, shownTime(examination.opens_at, language)),
                line(
                  words.closesAt,
                  shownTime(examination.closes_at, language),
                ),
                end !== undefined &&
                  line(words.endsAt, shownTime(end, language)),
                ...(schedule ?? []).map((part) =>
                  line(
                    titleOf(part.test_part),
                    shownWindow(part.opens_at, part.closes_at, language),
                  ),
                ),
                offered.length === 0
                  ? words.noSupportsFixed
                  : words.supportsFixed(saidSupports(offered, needs, language)),
                keys !== undefined &&
                  line(words.browserExamKeys, keys.join(", ")),
              ]),
          ...fixedByPublication(settingsOf(examination), test, words, true),
          // One that is on may still be turned off, by its own box.
          !examination.score_board && words.boardOff,
        ]}
      />
    </section>
  );
}
