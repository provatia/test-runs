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
import { Button, Highlight } from "../../components/index.ts";
import { needRules } from "../../forms/access-needs/needs.ts";
import { contextFaults } from "../../forms/attempt-context.tsx";
import { Restorable, useSavedDraft } from "../../forms/drafts.tsx";
import { Details } from "../../forms/form.tsx";
import { useLanguage, useStrings } from "../../locales/localization.tsx";
import {
  accessNeedsStrings,
  examinationsStrings,
} from "../../locales/part-strings.ts";
import { Page } from "../../navigation/page.tsx";
import { useNavigate, useQuery } from "../../navigation/routing.tsx";
import { shownEnd } from "../../time/shown.ts";
import { HOUR_MILLISECONDS } from "../../time/units.ts";
import { useToast } from "../../toast.tsx";
import { isGroupOfOtherRooms } from "./entering.ts";
import { useOffered } from "./offered.ts";
import { SavedForm } from "./saved-form.tsx";
import { groupsOf, Sentence, type Takers } from "./sentence.tsx";
import { SettingsFields } from "./settings/fields.tsx";
import {
  LostCohortScores,
  OfferFields,
  TitleField,
} from "./settings/offer.tsx";
import { OFFERED_NEEDS } from "./settings/question-screen.tsx";
import { settingsRules } from "./settings/rules.ts";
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

/**
 * `settings` with `test` in place of the test `before`, and the device check
 * that fits it unless a person has set another.
 */
function offering(settings: Settings, test: Test, before?: Test): Settings {
  const proposed = before?.device_check ?? NEW_SETTINGS.deviceCheck;
  return {
    ...settings,
    test: test.id,
    version: test.version,
    deviceCheck:
      settings.deviceCheck === proposed
        ? test.device_check
        : settings.deviceCheck,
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

/** The most characters of a title. */
const TITLE_LENGTH = 200;

/**
 * The title of `entered` where none is written: that of its test, with the
 * names of its groups where they fit.
 */
function usualTitleOf({ test, takers }: EnteredExamination): string {
  const title = test?.title ?? "";
  const whole = [title, ...groupsOf(takers).map(({ name }) => name)]
    .filter((part) => part !== "")
    .join(", ");
  return whole.length > TITLE_LENGTH ? title : whole;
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
  asChangeOf: (
    entered: EnteredExamination,
    created: Examination,
  ): EnteredExamination => ({ ...entered, created }),
};

/** An examination that another is made like, and the test it offers. */
interface Model {
  readonly examination: ExaminationInFull;
  readonly test: Test;
  /** Whether it is for the absent of that one, who are entered next. */
  readonly isForAbsent: boolean;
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
        ? offered === undefined
          ? NEW_SETTINGS
          : offering(NEW_SETTINGS, offered)
        : likenessOf(model.examination, scopes),
    ),
    test: offered,
    takers: model?.isForAbsent === true ? "later" : undefined,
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
    const left: string[] = [];
    let isOfOtherRooms = true;
    for (const { id: group, name } of groupsOf(chosen)) {
      const answer = await entering.answerTo<AddedEntries>(
        "POST",
        `/v1/examinations/${id}/entries`,
        { body: { group } },
      );
      if (answer?.ok !== true) {
        left.push(name);
        isOfOtherRooms &&= isGroupOfOtherRooms(answer);
      }
    }
    if (left.length > 0) {
      // The draft is there, and its screen leads to its candidates.
      const names = new Intl.ListFormat(language).format(left);
      say(
        isOfOtherRooms
          ? words.notEnteredOfOtherRooms(names)
          : words.notEntered(names),
      );
    }
    navigate(
      model?.isForAbsent === true
        ? `/examinations/${model.examination.id}/absent`
        : `/examinations/${id}`,
    );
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
          ...contextFaults(settings.context),
        ];
        if (faults.length > 0) {
          creating.refuse(...faults);
          return;
        }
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
              ...offering(settings, chosen, test),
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
        onChange={(given) => fields.onChange({ ...settings, ...given })}
      />
      <LostCohortScores
        count={
          settings.test === usual.settings.test
            ? 0
            : usual.settings.cohortScores.length
        }
      />
      <p role="status">
        {Date.parse(settings.closesAt) > Date.now() ? (
          words.consequence(shownEnd(settings.closesAt, language))
        ) : (
          <Highlight>{words.hoursPassed}</Highlight>
        )}
      </p>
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

/** The creation of an examination like the one of `id`, or for its absent. */
function LikeExamination({
  id,
  isForAbsent,
  scopes,
}: {
  readonly id: string;
  readonly isForAbsent: boolean;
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
  const draftKey = `examination ${isForAbsent ? "for the absent of" : "like"} ${id}`;
  return (
    <>
      <p>{words.likeness(examination.title)}</p>
      <Restorable draftKey={draftKey}>
        <NewExaminationForm
          model={{ examination, test: test.value, isForAbsent }}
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
 * The screen, whose address may name an examination to make another like, one
 * whose absent it is for, or the test to offer.
 */
export function NewExamination({
  scopes,
}: {
  readonly scopes: readonly Scope[];
}): ReactNode {
  const strings = useStrings();
  const areaStrings = examinationsStrings.useStrings();
  const query = useQuery();
  const absent = query.get("absent");
  const like = absent ?? query.get("like");
  const test = query.get("test");
  return (
    <Page
      title={areaStrings.examinations.create}
      parent={{ to: "/examinations", title: strings.areas.examinations }}
    >
      {like !== null ? (
        <LikeExamination
          key={like}
          id={like}
          isForAbsent={absent !== null}
          scopes={scopes}
        />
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
