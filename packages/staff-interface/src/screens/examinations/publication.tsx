/**
 * The publication of a draft examination, whose button names for how many
 * candidates, with the credentials of the CAT engines of a test with
 * adaptive sections once the kernel asks for them, and what the kernel
 * finds that keeps the test from being delivered. While the draft has no
 * candidate, the button stands second to adding them, and while a question of
 * it is corrected in another examination alone, to taking the correction. A
 * draft that shares questions with another examination, or whose test has a
 * later version, is published once the staff member confirms it, having been
 * told so. What is published is the draft as the staff member read it.
 */
import type {
  Examination,
  ExaminationInFull,
  Test,
} from "@provatia/platform-client";
import { type ReactNode, useState } from "react";
import { flushSync } from "react-dom";

import { Diagnostics } from "../../api/diagnostics.tsx";
import { useLoaded } from "../../api/loading.ts";
import { type Read, useOperation } from "../../api/operation.ts";
import { errorAt, RefusedGroup } from "../../api/refusal.tsx";
import { Button, Dialog, Highlight } from "../../components/index.ts";
import {
  type CatEngine,
  CatEngineFields,
  engineMembers,
  engineRules,
  lacksEngines,
} from "../../forms/cat-engines.tsx";
import { Form } from "../../forms/form.tsx";
import { useLanguage, useStrings } from "../../locales/localization.tsx";
import { examinationsStrings } from "../../locales/part-strings.ts";
import { calledOf } from "./needs.tsx";
import { offeredPath } from "./offered.ts";
import { FixedByPublication } from "./settings/fixed.tsx";
import { KEYS } from "./settings/rules.ts";
import { correctedOf, hasSaid, SaidOfTest } from "./shared-items.tsx";

/**
 * Who lacks a score that the test needs, or a part where it has no other than
 * those candidates choose, and how many take how many of these: both may still
 * come, and keep nothing back.
 */
function Lacking({
  examination: { candidate_needs: needs },
}: {
  readonly examination: ExaminationInFull;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const list = new Intl.ListFormat(useLanguage());
  const taken = needs?.parts_taken ?? [];
  const without = needs?.every_part_chosen
    ? taken.find(({ parts }) => parts === 0)
    : undefined;
  const told = taken.filter((each) => each !== without);
  return (
    <>
      {(needs?.scores ?? []).map((score) =>
        score.missing === undefined || score.missing === 0 ? null : (
          <p key={score.identifier}>
            <Highlight>
              {words.without(score.missing, calledOf(score))}
            </Highlight>
          </p>
        ),
      )}
      {without === undefined ? null : (
        <p>
          <Highlight>{words.withoutPart(without.entries)}</Highlight>
        </p>
      )}
      {told.length === 0 ? null : (
        <p>
          {words.chosenParts}:{" "}
          {list.format(
            told.map(({ entries, parts }) => words.taking(entries, parts)),
          )}
          .
        </p>
      )}
    </>
  );
}

/** What publishes `examination`, read as `read`. */
export function Publication({
  examination,
  read,
  onPublished,
}: {
  readonly examination: ExaminationInFull;
  readonly read: Read;
  readonly onPublished: () => void;
}): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().examinations;
  const publishing = useOperation();
  const [engines, setEngines] = useState<readonly CatEngine[]>([]);
  /** The draft that the staff member is asked about, as it was then. */
  const [asked, setAsked] = useState<{
    readonly examination: ExaminationInFull;
    readonly read: Read;
  }>();
  const isUncorrected = correctedOf(examination).size > 0;
  const isForNobody = examination.entries === 0;
  const { refusal } = publishing;
  const rules = {
    ...engineRules(engines, strings),
    precondition_failed: strings.problems.examination_changed,
    // The settings take the keys.
    [KEYS]:
      (examination.browser_exam_keys ?? []).length === 0
        ? words.browserExamKeyNeeded
        : words.browserExamKeysOutdated,
  };
  const { errorMessage: keysRefused } = errorAt(refusal, rules, KEYS);
  // The test says whether candidates see the solutions they are to see, and
  // whether a time ends it for whoever leaves a question open.
  const isTestRead =
    examination.candidates_read === "score_responses_and_solutions" ||
    examination.end_waits_for_answers;
  const { value: test, refusal: unread } = useLoaded<Test>(
    isTestRead
      ? offeredPath(examination.test, examination.test_version)
      : undefined,
  );

  const publish = async (changes: Read) => {
    const published = await publishing.send<Examination>(
      "POST",
      `/v1/examinations/${examination.id}/publication`,
      {
        changes,
        ...(engines.length === 0 ? {} : { body: engineMembers(engines) }),
      },
    );
    if (published !== undefined) {
      onPublished();
    }
  };

  if (isTestRead && test === undefined && unread === undefined) {
    // What it says moves the button that a pointer is about to press.
    return null;
  }
  return (
    <>
      {isForNobody ? (
        <p>{words.publicationBeforeCandidates}</p>
      ) : (
        <p className="staff-said">{words.publicationPurpose}</p>
      )}
      <FixedByPublication examination={examination} test={test} />
      <Lacking examination={examination} />
      <Form
        operation={publishing}
        rules={rules}
        onSubmit={async () => {
          if (hasSaid(examination)) {
            setAsked({ examination, read });
            return;
          }
          await publish(read);
        }}
      >
        {engines.length > 0 || lacksEngines(refusal) ? (
          <CatEngineFields
            engines={engines}
            rules={rules}
            refusal={refusal}
            onChange={setEngines}
          />
        ) : null}
        {keysRefused === undefined ? null : (
          <RefusedGroup>{keysRefused}</RefusedGroup>
        )}
        <Button
          variant={isForNobody || isUncorrected ? "secondary" : "primary"}
          type="submit"
        >
          {words.publish(examination.entries)}
        </Button>
      </Form>
      <Diagnostics entries={refusal?.problem?.errors ?? []} />
      {asked === undefined ? null : (
        <Dialog
          title={words.publishTitle(asked.examination.title)}
          confirmLabel={
            correctedOf(asked.examination).size > 0
              ? words.publishUncorrected
              : words.publish(asked.examination.entries)
          }
          onConfirm={async () => {
            // The focus is back on the button before the publication starts.
            flushSync(() => setAsked(undefined));
            await publish(asked.read);
          }}
          cancelLabel={strings.cancel}
          onCancel={() => setAsked(undefined)}
        >
          <SaidOfTest examination={asked.examination} changes />
        </Dialog>
      )}
    </>
  );
}
