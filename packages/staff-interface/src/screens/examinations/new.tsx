/**
 * Creating an examination, as a draft that nobody can enter yet, by
 * completing one sentence. What is rarely another than usual waits under
 * it.
 */
import type {
  AddedEntries,
  Examination,
  ExaminationInFull,
  Scope,
  Test,
} from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { useLoaded } from "../../api/loading.ts";
import { useOperation } from "../../api/operation.ts";
import { RefusalNotice } from "../../api/refusal.tsx";
import { Button } from "../../components/index.ts";
import { needRules } from "../../forms/access-needs/needs.ts";
import { Restorable, useSavedDraft } from "../../forms/drafts.tsx";
import { Details } from "../../forms/form.tsx";
import { shownEnd } from "../../language/time.ts";
import { accessNeedsStrings } from "../../locales/access-needs/strings.ts";
import { examinationsStrings } from "../../locales/examinations/strings.ts";
import { useLanguage, useStrings } from "../../locales/localization.tsx";
import { Page } from "../../navigation/page.tsx";
import { useNavigate, useQuery } from "../../navigation/routing.tsx";
import { HOUR_MILLISECONDS } from "../../time-units.ts";
import { useToast } from "../../toast.tsx";
import { isGroupOfOtherRooms } from "./entering.ts";
import { useOffered } from "./offered.ts";
import { Sentence, type Takers } from "./sentence.tsx";
import { SettingsFields } from "./settings/fields.tsx";
import {
  LostCohortScores,
  OfferFields,
  TitleField,
} from "./settings/offer.tsx";
import { OFFERED_NEEDS } from "./settings/question-screen.tsx";
import { faultsOf, settingsRules } from "./settings/rules.ts";
import { SavedForm } from "./saved-form.tsx";
import {
  asPermitted,
  changeOf,
  creationOf,
  likenessOf,
  NEW_SETTINGS,
  type Settings,
} from "./settings/settings.ts";

/** The hour a new examination opens at, and for how many hours. */
const USUAL_HOUR = 8;
const USUAL_HOURS = 3;

/** `settings` on the next weekday's morning. */
function usuallyTimed(settings: Settings): Settings {
  const opens = new Date();
  do {
    opens.setDate(opens.getDate() + 1);
  } while ([0, 6].includes(opens.getDay()));
  opens.setHours(USUAL_HOUR, 0, 0, 0);
  const closes = new Date(opens.getTime() + USUAL_HOURS * HOUR_MILLISECONDS);
  return {
    ...settings,
    opensAt: opens.toISOString(),
    closesAt: closes.toISOString(),
  };
}

/** What is entered of an examination. */
interface EnteredExamination {
  readonly settings: Settings;
  readonly test: Test | undefined;
  readonly takers: Takers | undefined;
  /** What an earlier saving, whose answer was lost, has created of it. */
  readonly created?: Examination;
}

/** The title of `entered` where none is written. */
function usualTitleOf({ test, takers }: EnteredExamination): string {
  return [
    test?.title,
    ...(takers === undefined || takers === "later" ? [] : [takers.name]),
  ]
    .filter((part) => part !== undefined)
    .join(", ");
}

/** How an examination is saved. */
const SAVING = {
  requestOf: (entered: EnteredExamination) => {
    const { settings: given, created } = entered;
    const settings = {
      ...given,
      title: given.title.trim() === "" ? usualTitleOf(entered) : given.title,
    };
    return created === undefined
      ? { path: "/v1/examinations", body: creationOf(settings) }
      : {
          path: `/v1/examinations/${created.id}`,
          body: changeOf(settings, created),
          isPatch: true,
        };
  },
  changeOf: (
    entered: EnteredExamination,
    created: Examination,
  ): EnteredExamination => ({ ...entered, created }),
};

/** An examination that another is made like, and the test it offers. */
interface Model {
  readonly examination: ExaminationInFull;
  readonly test: Test;
}

/** The sentence and what waits under it. */
function NewExaminationForm({
  model,
  offered = model?.test,
  draftKey,
  scopes,
}: {
  /** What the new examination starts as another of. */
  readonly model?: Model;
  /** The test it starts with. */
  readonly offered?: Test | undefined;
  /** The key under which it is kept while it is not created. */
  readonly draftKey: string;
  readonly scopes: readonly Scope[];
}): ReactNode {
  const strings = useStrings();
  const areaStrings = examinationsStrings.useStrings();
  const needs = accessNeedsStrings.useStrings();
  const words = areaStrings.examinations;
  const language = useLanguage();
  const say = useToast();
  const creating = useOperation();
  const navigate = useNavigate();
  const entering = useOperation();
  const [usual] = useState<EnteredExamination>(() => ({
    settings: usuallyTimed(
      model === undefined
        ? {
            ...NEW_SETTINGS,
            ...(offered && { test: offered.id, version: offered.version }),
          }
        : likenessOf(model.examination, scopes),
    ),
    test: offered,
    takers: undefined,
  }));
  const {
    draft: entered,
    setDraft: setEntered,
    isSaving,
    save,
  } = useSavedDraft(draftKey, usual, creating, SAVING);
  const { settings, test, takers } = entered;
  const { offered: outlined, isDrawn } = useOffered(settings, test);
  const change = (given: Partial<EnteredExamination>) => {
    setEntered((before) => ({ ...before, ...given }));
  };
  const usualTitle = usualTitleOf(entered);
  const rules = {
    ...settingsRules(settings, strings, areaStrings),
    ...needRules(creating.refusal, OFFERED_NEEDS, needs),
    "/takers": words.whomRule,
  };
  const fields = {
    settings,
    rules,
    refusal: creating.refusal,
    onChange: (changed: Settings) => {
      change({ settings: asPermitted(changed, settings, scopes) });
    },
  };

  const showCreated = async (
    { id }: Examination,
    { takers: chosen }: EnteredExamination,
  ) => {
    if (chosen !== undefined && chosen !== "later") {
      const answer = await entering.answerTo<AddedEntries>(
        "POST",
        `/v1/examinations/${id}/entries`,
        { body: { group: chosen.id } },
      );
      if (answer?.ok !== true) {
        // The draft is there, and its screen asks for its candidates.
        say(
          isGroupOfOtherRooms(answer)
            ? words.groupOfOtherRooms
            : words.notEntered(chosen.name),
        );
      }
    }
    navigate(`/examinations/${id}`);
  };

  if (!isDrawn) {
    return null;
  }
  return (
    <SavedForm
      operation={creating}
      rules={rules}
      isAlone
      layout="section"
      isSaving={isSaving}
      buttons={
        <Button variant="primary" type="submit">
          {words.submitCreate}
        </Button>
      }
      onSubmit={() => {
        const faults = [
          ...(test === undefined ? ["/test"] : []),
          ...(takers === undefined ? ["/takers"] : []),
          ...faultsOf(settings),
        ];
        if (faults.length > 0) {
          creating.refuse(...faults);
          return;
        }
        // The operations show a refusal, and never reject.
        save(showCreated);
      }}
    >
      <Sentence
        settings={settings}
        test={test}
        takers={takers}
        onTest={(chosen) => {
          change({
            test: chosen,
            settings: {
              ...settings,
              test: chosen.id,
              version: chosen.version,
              // Those of the examination it is made like name its test.
              cohortScores:
                chosen.id === usual.settings.test
                  ? usual.settings.cohortScores
                  : NEW_SETTINGS.cohortScores,
            },
          });
          creating.refuse();
        }}
        onTakers={(chosen) => {
          change({ takers: chosen });
          creating.refuse();
        }}
        onChange={(given) => {
          fields.onChange({ ...settings, ...given });
        }}
      />
      <LostCohortScores
        count={
          settings.test === usual.settings.test
            ? 0
            : usual.settings.cohortScores.length
        }
      />
      <p>{words.consequence(shownEnd(settings.closesAt ?? "", language))}</p>
      <Details
        label={words.moreSettings}
        refusal={creating.refusal}
        isFilled={model !== undefined}
      >
        <TitleField {...fields} usual={usualTitle} />
        {test === undefined ? null : (
          <OfferFields {...fields} latest={test.version} />
        )}
        <SettingsFields {...fields} offered={outlined} scopes={scopes} />
      </Details>
    </SavedForm>
  );
}

/** The creation of an examination like the one of `id`. */
function LikeExamination({
  id,
  scopes,
}: {
  readonly id: string;
  readonly scopes: readonly Scope[];
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const read = useLoaded<ExaminationInFull>(`/v1/examinations/${id}`);
  const examination = read.value;
  const test = useLoaded<Test>(
    examination === undefined ? undefined : `/v1/tests/${examination.test}`,
  );
  if (examination === undefined || test.value === undefined) {
    return <RefusalNotice refusal={read.refusal ?? test.refusal} />;
  }
  const draftKey = `examination like ${id}`;
  return (
    <>
      <p>{words.likeness(examination.title)}</p>
      <Restorable draftKey={draftKey}>
        <NewExaminationForm
          model={{ examination, test: test.value }}
          draftKey={draftKey}
          scopes={scopes}
        />
      </Restorable>
    </>
  );
}

/** The key under which an examination like no other is kept. */
const DRAFT = "examination";

/** The creation of an examination of the test `id`. */
function ExaminationOfTest({
  id,
  scopes,
}: {
  readonly id: string;
  readonly scopes: readonly Scope[];
}): ReactNode {
  const { value: test, refusal } = useLoaded<Test>(`/v1/tests/${id}`);
  const draftKey = `${DRAFT} of ${id}`;
  return test === undefined ? (
    <RefusalNotice refusal={refusal} />
  ) : (
    <Restorable draftKey={draftKey}>
      <NewExaminationForm offered={test} draftKey={draftKey} scopes={scopes} />
    </Restorable>
  );
}

/**
 * The screen, whose address may name an examination to make another like, or
 * the test to offer.
 */
export function NewExamination({
  scopes,
}: {
  readonly scopes: readonly Scope[];
}): ReactNode {
  const strings = useStrings();
  const areaStrings = examinationsStrings.useStrings();
  const query = useQuery();
  const like = query.get("like");
  const test = query.get("test");
  return (
    <Page
      title={areaStrings.examinations.create}
      parent={{ to: "/examinations", title: strings.areas.examinations }}
    >
      {like !== null ? (
        <LikeExamination key={like} id={like} scopes={scopes} />
      ) : test !== null ? (
        <ExaminationOfTest key={test} id={test} scopes={scopes} />
      ) : (
        <Restorable draftKey={DRAFT}>
          <NewExaminationForm draftKey={DRAFT} scopes={scopes} />
        </Restorable>
      )}
    </Page>
  );
}
