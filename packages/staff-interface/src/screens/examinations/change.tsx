/**
 * Changing the settings of an examination, as far as its state allows: the
 * fields of those that still change, and the values of those that no longer do.
 */
import type {
  Examination,
  ExaminationInFull,
  Scope,
  Test,
} from "@provatia/platform-client";
import type { ReactNode } from "react";

import { useLoaded } from "../../api/loading.ts";
import { disputed, rebased } from "../../api/merge-patch.ts";
import { type Read, useOperation } from "../../api/operation.ts";
import { changedAt } from "../../api/refusal.tsx";
import { Button, Popover } from "../../components/index.ts";
import { needRules } from "../../forms/access-needs/needs.ts";
import { Restorable, useSentDraft } from "../../forms/drafts.tsx";
import { sentenceCase } from "../../language/sentence-case.ts";
import { useLanguage, useStrings } from "../../locales/localization.tsx";
import {
  accessNeedsStrings,
  examinationsStrings,
} from "../../locales/part-strings.ts";
import { Page, UnreadPage } from "../../navigation/page.tsx";
import { Link, useNavigate } from "../../navigation/routing.tsx";
import { useToast } from "../../toast.tsx";
import { EarlierEnd } from "./closing.tsx";
import { madeOf, type Offered, useOffered } from "./offered.ts";
import { printedQuery } from "./rooms/printed-before.tsx";
import { SavedForm } from "./saved-form.tsx";
import { TestChoice } from "./sentence.tsx";
import { SettingsFields } from "./settings/fields.tsx";
import { FixedSettings } from "./settings/fixed.tsx";
import { type FieldsProps, usePermitted } from "./settings/group.tsx";
import { LostWithTest, OfferFields, TitleField } from "./settings/offer.tsx";
import { OFFERED_NEEDS } from "./settings/question-screen.tsx";
import { settingsRules } from "./settings/rules.ts";
import {
  changeOf,
  membersOf,
  type Settings,
  settingsOf,
  withFixed,
  withTest,
} from "./settings/settings.ts";
import { WindowFields } from "./settings/times.tsx";

/** The test a draft, `examination`, offers, and how often it is taken. */
function DraftOffer({
  examination,
  offered,
  onChoose,
  ...fields
}: FieldsProps & {
  readonly examination: ExaminationInFull;
  /** The test it offers, or the one chosen in its place. */
  readonly offered: Offered;
  readonly onChoose: (test: Test) => void;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const language = useLanguage();
  const { test_title: title = "" } = examination;
  const { settings } = fields;
  return (
    <>
      <div className="provatia-field">
        <span className="provatia-field-label">{words.test}</span>
        <div>
          <Popover label={offered.test?.title ?? title}>
            <TestChoice onChoose={onChoose} />
          </Popover>
          {offered.test === undefined ? null : (
            <p className="provatia-field-description">
              {sentenceCase(madeOf(offered.test, words, language), language)}
            </p>
          )}
        </div>
      </div>
      <LostWithTest before={settingsOf(examination)} test={settings.test} />
      <OfferFields
        key={settings.test}
        {...fields}
        latest={Math.max(offered.test?.version ?? 1, settings.version)}
      />
    </>
  );
}

interface ChangedExamination {
  readonly settings: Settings;
  /** The examination as it was when the first of them was changed. */
  readonly held: ExaminationInFull;
  /** The entity tag `held` was read with. */
  readonly tag: string | undefined;
  /** The test chosen in place of the one it offers. */
  readonly chosen: Test | undefined;
  /**
   * The JSON pointers of what somebody else changed too, before `held` was
   * read.
   */
  readonly changed?: readonly string[];
}

/** The form that changes the settings of `examination`. */
function ChangeForm({
  examination,
  read,
  draftKey,
  scopes,
  choosesMarkers,
}: {
  readonly examination: ExaminationInFull;
  /** What a change of the examination is made on, as it was read last. */
  readonly read: Read;
  readonly scopes: readonly Scope[];
  /** Whether the staff member chooses who marks it. */
  readonly choosesMarkers: boolean;
  /** The key the settings are kept under while they are not sent. */
  readonly draftKey: string;
}): ReactNode {
  const strings = useStrings();
  const areaStrings = examinationsStrings.useStrings();
  const needs = accessNeedsStrings.useStrings();
  const say = useToast();
  const saving = useOperation();
  const navigate = useNavigate();
  // What is sent is what was changed of the examination as it was then, and
  // nothing a colleague has changed since.
  const { draft, setDraft, isSaving, save } = useSentDraft<ChangedExamination>(
    draftKey,
    {
      settings: settingsOf(examination),
      held: examination,
      tag: read.tag,
      chosen: undefined,
    },
  );
  // Refused for a colleague's change, or entered before a publication, a close,
  // or a release, the settings are changed over the examination as it is now.
  if (
    examination.state !== draft.held.state ||
    examination.first_released_at !== draft.held.first_released_at ||
    (saving.refusal?.status === 412 &&
      read.tag !== undefined &&
      read.tag !== draft.tag)
  ) {
    const now = settingsOf(examination);
    setDraft({
      ...draft,
      settings: withFixed(
        rebased(draft.settings, settingsOf(draft.held), now),
        examination,
      ),
      held: examination,
      tag: read.tag,
      changed: disputed(
        membersOf(draft.settings),
        membersOf(settingsOf(draft.held)),
        membersOf(now),
      ),
    });
  }
  const { settings, held, chosen, changed = [] } = draft;
  const permitted = usePermitted(settings, scopes);
  const { offered, isDrawn } = useOffered(settings, chosen);
  const body = changeOf(settings, held);
  const rules = {
    ...settingsRules(settings, areaStrings, held.rooms),
    ...needRules(saving.refusal, OFFERED_NEEDS, needs),
    ...Object.fromEntries(
      changed
        .filter((pointer) => (pointer.split("/")[1] ?? "") in body)
        .map((pointer) => [
          changedAt(pointer),
          strings.changedMeanwhile(
            pointer === "/title" ? held.title : undefined,
          ),
        ]),
    ),
  };
  const fields = {
    settings,
    rules,
    refusal: saving.refusal,
    onChange: (changed: Settings) => {
      setDraft({
        ...draft,
        settings: examination.state === "draft" ? permitted(changed) : changed,
      });
    },
  };
  const { state } = examination;

  const send = async () => {
    const path = `/v1/examinations/${examination.id}`;
    const isSaved =
      Object.keys(body).length === 0 ||
      (await saving.send<Examination>("PATCH", path, {
        body,
        mediaType: "application/merge-patch+json",
        changes: { ...read, value: held, tag: draft.tag },
      })) !== undefined;
    if (isSaved) {
      say(strings.saved);
      const isPrinted =
        examination.state === "published" &&
        examination.entries > 0 &&
        ("opens_at" in body || "closes_at" in body);
      navigate(
        `/examinations/${examination.id}${
          isPrinted ? printedQuery(areaStrings.rooms.formerTimes) : ""
        }`,
      );
    }
    return isSaved;
  };

  if (!isDrawn) {
    return null;
  }
  return (
    <>
      <SavedForm
        operation={saving}
        rules={rules}
        layout="column"
        isSaving={isSaving}
        buttons={
          <Button variant="primary" type="submit">
            {strings.save}
          </Button>
        }
        onSubmit={() => save(send)}
      >
        <TitleField {...fields} />
        <p role="status">
          {"title" in body &&
          held.score_reports &&
          held.first_released_at !== undefined
            ? areaStrings.examinations.reportsRetitled(settings.scoreReports)
            : null}
        </p>
        {state === "draft" ? (
          <DraftOffer
            {...fields}
            examination={examination}
            offered={offered}
            onChoose={(test) => {
              setDraft({
                ...draft,
                chosen: test,
                settings: withTest(settings, settingsOf(held), test),
              });
            }}
          />
        ) : null}
        {state === "closed" ? null : (
          <>
            <WindowFields {...fields} test={offered.test} />
            <EarlierEnd
              examination={examination}
              closesAt={settings.closesAt}
            />
          </>
        )}
        <SettingsFields
          {...fields}
          examination={examination}
          offered={offered}
          scopes={scopes}
          choosesMarkers={choosesMarkers}
        />
      </SavedForm>
      <FixedSettings examination={examination} test={offered.test} />
    </>
  );
}

/** The screen that changes the settings of the examination `id`. */
export function ChangeExamination({
  id,
  scopes,
  choosesMarkers = false,
}: {
  readonly id: string;
  readonly scopes: readonly Scope[];
  /** Whether the staff member chooses who marks it. */
  readonly choosesMarkers?: boolean;
}): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().examinations;
  const { value, tag, refusal, renew } = useLoaded<ExaminationInFull>(
    `/v1/examinations/${id}`,
  );
  const draftKey = `settings ${id}`;
  const parent = {
    to: `/examinations/${id}`,
    title: value?.title ?? strings.areas.examinations,
  };
  if (value === undefined) {
    return (
      <UnreadPage title={words.settings} parent={parent} refusal={refusal} />
    );
  }
  const { state, test, test_title: title, test_version: version } = value;
  const offered = `${title ?? test}, ${strings.content.versionNumber(version)}`;
  return (
    <Page
      title={words.settings}
      parent={parent}
      lead={
        <>
          <p>
            {words.offers}{" "}
            {scopes.includes("content:read") ? (
              <Link to={`/item-bank/${test}/versions/${String(version)}`}>
                {offered}
              </Link>
            ) : (
              offered
            )}
          </p>
          {state === "closed" && value.first_released_at === undefined ? (
            <p>{words.changePurpose}</p>
          ) : null}
        </>
      }
    >
      <Restorable draftKey={draftKey}>
        <ChangeForm
          examination={value}
          read={{ tag, renew }}
          draftKey={draftKey}
          scopes={scopes}
          choosesMarkers={choosesMarkers}
        />
      </Restorable>
    </Page>
  );
}
