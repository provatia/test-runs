/**
 * Creating an examination, as a draft that nobody can enter yet, by
 * completing one sentence. What is rarely another than usual waits under
 * it.
 */
import type {
  AddedEntries,
  Examination,
  ExaminationInFull,
  Me,
  Scope,
  Test,
} from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { request } from "../../api/api.ts";
import { useLoaded } from "../../api/loading.ts";
import { useOperation } from "../../api/operation.ts";
import { RefusalNotice } from "../../api/refusal.tsx";
import { Button, Checkbox, Highlight } from "../../components/index.ts";
import { needRules } from "../../forms/access-needs/needs.ts";
import { Restorable, useSavedDraft } from "../../forms/drafts.tsx";
import { Details } from "../../forms/form.tsx";
import { useLanguage, useStrings } from "../../locales/localization.tsx";
import {
  accessNeedsStrings,
  examinationsStrings,
} from "../../locales/part-strings.ts";
import { Page } from "../../navigation/page.tsx";
import { useNavigate, useQuery } from "../../navigation/routing.tsx";
import { currentTime } from "../../time/current.ts";
import { shownAt, shownEnd } from "../../time/shown.ts";
import { HOUR_MILLISECONDS } from "../../time/units.ts";
import { useToast } from "../../toast.tsx";
import { isGroupOfOtherRooms } from "./entering.ts";
import { EachNeeds } from "./needs.tsx";
import { useOffered } from "./offered.ts";
import { SavedForm } from "./saved-form.tsx";
import { GROUPS_NAMED, groupsOf, Sentence, type Takers } from "./sentence.tsx";
import { SettingsFields } from "./settings/fields.tsx";
import { usePermitted } from "./settings/group.tsx";
import { LostWithTest, OfferFields, TitleField } from "./settings/offer.tsx";
import { OFFERED_NEEDS } from "./settings/question-screen.tsx";
import { NoSolutions } from "./settings/results.tsx";
import { settingsRules } from "./settings/rules.ts";
import {
  changeOf,
  creationOf,
  isEndless,
  isUntimed,
  likenessOf,
  NEW_SETTINGS,
  type Settings,
  withTest,
} from "./settings/settings.ts";

/** The hour a new examination opens at, and for how many hours. */
const USUAL_HOUR = 8;
const USUAL_HOURS = 3;

/** `settings` on the next weekday's morning. */
function usuallyTimed(settings: Settings): Settings {
  const opens = new Date(currentTime());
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
 * `settings` with `test` in place of that of `before`, and with the device
 * check that fits it unless `isCheckSet`.
 */
function offering(
  settings: Settings,
  before: Settings,
  test: Test,
  isCheckSet: boolean,
): Settings {
  return {
    ...withTest(settings, before, test),
    deviceCheck: isCheckSet ? settings.deviceCheck : test.device_check,
  };
}

interface EnteredExamination {
  readonly settings: Settings;
  readonly test: Test | undefined;
  readonly takers: Takers | undefined;
  /**
   * Whether the device check is one that a person has set, or that of the
   * examination it is made like, which another test leaves as it is.
   */
  readonly isCheckSet: boolean;
  /** What an earlier saving, whose answer was lost, has created of it. */
  readonly created?: Examination;
}

/** The most characters of a title. */
const TITLE_LENGTH = 200;

/**
 * The title of `entered` where none is written: that of its test, with the
 * names of its groups where they are few and fit.
 */
function usualTitleOf({ test, takers }: EnteredExamination): string {
  const title = test?.title ?? "";
  const groups = groupsOf(takers);
  const whole = [title, ...groups.map(({ name }) => name)]
    .filter((part) => part !== "")
    .join(", ");
  return groups.length > GROUPS_NAMED || whole.length > TITLE_LENGTH
    ? title
    : whole;
}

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

/** Who creates an examination. */
interface Creator {
  readonly scopes: readonly Scope[];
  /**
   * Is given the staff member again once they have created one, which may
   * have assigned them to it.
   */
  readonly onMeChanged: (me: Me) => void;
}

/**
 * Until when candidates can start the examination of `settings`, and what ends
 * its `test` for them: where nothing does, that everyone stops at the last
 * start is offered.
 */
function Ending({
  settings,
  test,
  onChange,
}: {
  readonly settings: Settings;
  readonly test: Test | undefined;
  readonly onChange: (settings: Settings) => void;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const language = useLanguage();
  const { closesAt, endsAt } = settings;
  const isToCome = Date.parse(closesAt) > currentTime();
  const stopsThen = endsAt === closesAt;
  return (
    <>
      <p role="status">
        {isToCome ? (
          [
            words.startsUntil(shownEnd(closesAt, language)),
            isEndless(settings, test)
              ? words.endless
              : Number.isNaN(Date.parse(endsAt))
                ? words.goesOn
                : words.everyoneStops(shownAt(endsAt, language)),
          ].join(" ")
        ) : (
          <Highlight>{words.hoursPassed}</Highlight>
        )}
      </p>
      {isToCome && isUntimed(settings, test) && (stopsThen || endsAt === "") ? (
        <Checkbox
          label={words.stopEveryone(shownAt(closesAt, language))}
          isSelected={stopsThen}
          onChange={(isSelected) => {
            onChange({ ...settings, endsAt: isSelected ? closesAt : "" });
          }}
        />
      ) : null}
    </>
  );
}

/**
 * Which version of its test an examination made like `model` has, where the
 * test was changed since that one, and the way to the other version.
 */
function VersionOfLike({
  model: { examination, test },
  settings,
  onChange,
}: {
  readonly model: Model;
  readonly settings: Settings;
  readonly onChange: (settings: Settings) => void;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const { test_version: former } = examination;
  const { version: latest } = test;
  if (settings.test !== examination.test || latest === former) {
    return null;
  }
  const isLatest = settings.version === latest;
  const other = isLatest ? former : latest;
  return (
    <div>
      <p role="status">
        {isLatest
          ? words.likeLatest(latest)
          : words.earlierVersion(settings.version, latest)}
      </p>
      <Button
        variant="text"
        onPress={() => onChange({ ...settings, version: other })}
      >
        {words.useTestVersion(other)}
      </Button>
    </div>
  );
}

/** The sentence and what waits under it. */
function NewExaminationForm({
  model,
  offered = model?.test,
  draftKey,
  scopes,
  onMeChanged,
}: Creator & {
  /** What the new examination starts as another of. */
  readonly model?: Model;
  /** The test it starts with. */
  readonly offered?: Test | undefined;
  /** The key under which it is kept while it is not created. */
  readonly draftKey: string;
}): ReactNode {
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
          : offering(NEW_SETTINGS, NEW_SETTINGS, offered, false)
        : // Of the test as it was corrected since.
          {
            ...likenessOf(model.examination, scopes),
            version: model.test.version,
          },
    ),
    test: offered,
    takers: model?.isForAbsent === true ? "later" : undefined,
    isCheckSet: model !== undefined,
  }));
  const {
    draft: entered,
    setDraft: setEntered,
    isSaving,
    save,
  } = useSavedDraft(draftKey, usual, creating, SAVING);
  const { settings, test, takers, isCheckSet } = entered;
  const { offered: outlined, isDrawn } = useOffered(settings, test);
  const change = (given: Partial<EnteredExamination>) => {
    setEntered((before) => ({ ...before, ...given }));
  };
  const permitted = usePermitted(settings, scopes);
  const usualTitle = usualTitleOf(entered);
  const rules = {
    ...settingsRules(settings, areaStrings),
    ...needRules(creating.refusal, OFFERED_NEEDS, needs),
    "/takers": words.whomRule,
  };
  const fields = {
    settings,
    rules,
    refusal: creating.refusal,
    onChange: (changed: Settings) => {
      change({
        settings: permitted(changed),
        isCheckSet: isCheckSet || changed.deviceCheck !== settings.deviceCheck,
      });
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
    // Not read, they are told by a refusal, or by the page read anew.
    const own = await request<Me>("GET", "/v1/me");
    if (own.ok) {
      onMeChanged(own.value);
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
            settings: offering(settings, usual.settings, chosen, isCheckSet),
          });
          creating.refuse();
        }}
        onTakers={(chosen) => {
          change({ takers: chosen });
          creating.refuse();
        }}
        onChange={(given) => {
          const { closesAt = settings.closesAt } = given;
          fields.onChange({
            ...settings,
            ...given,
            // An end for everyone at the last start stays at it.
            endsAt:
              settings.endsAt === settings.closesAt
                ? closesAt
                : settings.endsAt,
          });
        }}
      />
      {model === undefined ? null : (
        <VersionOfLike
          model={model}
          settings={settings}
          onChange={fields.onChange}
        />
      )}
      <LostWithTest before={usual.settings} test={settings.test} />
      <EachNeeds needs={outlined.test?.candidate_needs} />
      <NoSolutions settings={settings} offered={outlined.test} isDraft />
      <Ending
        settings={settings}
        test={outlined.test}
        onChange={fields.onChange}
      />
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
  ...creator
}: Creator & {
  readonly id: string;
  readonly isForAbsent: boolean;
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
          {...creator}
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
  ...creator
}: Creator & {
  readonly id: string;
}): ReactNode {
  const { value: test, refusal } = useLoaded<Test>(`/v1/tests/${id}`);
  const draftKey = `${DRAFT} of ${id}`;
  return test === undefined ? (
    <RefusalNotice refusal={refusal} />
  ) : (
    <Restorable draftKey={draftKey}>
      <NewExaminationForm offered={test} draftKey={draftKey} {...creator} />
    </Restorable>
  );
}

/**
 * The screen, whose address may name an examination to make another like, one
 * whose absent it is for, or the test to offer.
 */
export function NewExamination(creator: Creator): ReactNode {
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
          {...creator}
        />
      ) : test !== null ? (
        <ExaminationOfTest key={test} id={test} {...creator} />
      ) : (
        <Restorable draftKey={DRAFT}>
          <NewExaminationForm draftKey={DRAFT} {...creator} />
        </Restorable>
      )}
    </Page>
  );
}
