/**
 * Changing the settings of an examination, as far as its state allows: every
 * one of a draft; the title, the times, what candidates see, the context,
 * and, until the first candidate starts, the times of the test parts of a
 * published one; and the title and what candidates see of a closed one.
 */
import type {
  Examination,
  ExaminationInFull,
  Scope,
  Test,
} from "@provatia/platform-client";
import type { ReactNode } from "react";

import { request } from "../../api/api.ts";
import { useLoaded } from "../../api/loading.ts";
import { type Read, useOperation } from "../../api/operation.ts";
import { Button, Popover } from "../../components/index.ts";
import { needRules } from "../../forms/access-needs/needs.ts";
import { Restorable, useSentDraft } from "../../forms/drafts.tsx";
import { accessNeedsStrings } from "../../locales/access-needs/strings.ts";
import { examinationsStrings } from "../../locales/examinations/strings.ts";
import { useStrings } from "../../locales/localization.tsx";
import { Page, UnreadPage } from "../../navigation/page.tsx";
import { Link, useNavigate } from "../../navigation/routing.tsx";
import { useToast } from "../../toast.tsx";
import { TestChoice } from "./sentence.tsx";
import { SettingsFields } from "./settings/fields.tsx";
import type { FieldsProps } from "./settings/group.tsx";
import {
  LostCohortScores,
  OfferFields,
  TitleField,
} from "./settings/offer.tsx";
import { OFFERED_NEEDS } from "./settings/question-screen.tsx";
import { faultsOf, settingsRules } from "./settings/rules.ts";
import { type Offered, useOffered } from "./offered.ts";
import { SavedForm } from "./saved-form.tsx";
import {
  asPermitted,
  changeOf,
  type Settings,
  settingsOf,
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
  const { test, test_title: title = "", cohort_scores: scores } = examination;
  const { settings } = fields;
  return (
    <>
      <div className="provatia-field">
        <span className="provatia-field-label">{words.test}</span>
        <div>
          <Popover label={offered.test?.title ?? title}>
            <TestChoice onChoose={onChoose} />
          </Popover>
        </div>
      </div>
      <LostCohortScores
        count={settings.test === test ? 0 : (scores?.length ?? 0)}
      />
      <OfferFields
        key={settings.test}
        {...fields}
        latest={Math.max(offered.test?.version ?? 1, settings.version)}
      />
    </>
  );
}

/** The settings of an examination as they are changed. */
interface ChangedExamination {
  readonly settings: Settings;
  /** The examination as it was when the first of them was changed. */
  readonly held: ExaminationInFull;
  /** The entity tag `held` was read with. */
  readonly tag: string | undefined;
  /** The test chosen in place of the one it offers. */
  readonly chosen: Test | undefined;
}

/**
 * `settings`, changed from those of `before`, as the same changes of those
 * of `now`.
 */
function rebased(
  settings: Settings,
  before: Settings,
  now: Settings,
): Settings {
  const isChanged = (name: keyof Settings) =>
    JSON.stringify(settings[name]) !== JSON.stringify(before[name]);
  return Object.fromEntries(
    (Object.keys(now) as (keyof Settings)[]).map((name) => [
      name,
      isChanged(name) ? settings[name] : now[name],
    ]),
  ) as unknown as Settings;
}

/** The form that changes the settings of `examination`. */
function ChangeForm({
  examination,
  read,
  draftKey,
  scopes,
}: {
  readonly examination: ExaminationInFull;
  /** What a change of the examination is made on, as it was read last. */
  readonly read: Read;
  /** The scopes of the staff member. */
  readonly scopes: readonly Scope[];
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
  // Refused for a colleague's change, the settings are changed over the
  // examination as it is read again.
  if (
    saving.refusal?.status === 412 &&
    read.tag !== undefined &&
    read.tag !== draft.tag
  ) {
    setDraft({
      ...draft,
      settings: rebased(
        draft.settings,
        settingsOf(draft.held),
        settingsOf(examination),
      ),
      held: examination,
      tag: read.tag,
    });
  }
  const { settings, held, chosen } = draft;
  const { offered, isDrawn } = useOffered(settings, chosen);
  const rules = {
    ...settingsRules(settings, strings, areaStrings),
    ...needRules(saving.refusal, OFFERED_NEEDS, needs),
  };
  const fields = {
    settings,
    rules,
    refusal: saving.refusal,
    onChange: (changed: Settings) => {
      setDraft({
        ...draft,
        settings:
          examination.state === "draft"
            ? asPermitted(changed, settings, scopes)
            : changed,
      });
    },
  };
  const { state } = examination;

  const send = async () => {
    const body = changeOf(settings, held);
    const path = `/v1/examinations/${examination.id}`;
    // Refused for a change, which may be this one, whose answer was lost.
    let isAsEntered = false;
    const renew = async () => {
      const now = await request<ExaminationInFull>("GET", path);
      if (now.ok) {
        const found = settingsOf(now.value);
        isAsEntered =
          JSON.stringify(rebased(settings, settingsOf(held), found)) ===
          JSON.stringify(found);
      }
      if (!isAsEntered) {
        await read.renew();
      }
    };
    const isSaved =
      Object.keys(body).length === 0 ||
      (await saving.send<Examination>("PATCH", path, {
        body,
        mediaType: "application/merge-patch+json",
        changes: { tag: draft.tag, renew },
      })) !== undefined ||
      isAsEntered;
    if (isSaved) {
      say(strings.saved);
      navigate(`/examinations/${examination.id}`);
    }
    return isSaved;
  };

  if (!isDrawn) {
    return null;
  }
  return (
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
      onSubmit={() => {
        const faults = [
          ...(typeof settings.opensAt === "string" ? [] : ["/opens_at"]),
          ...(typeof settings.closesAt === "string" ? [] : ["/closes_at"]),
          ...faultsOf(settings),
        ];
        if (faults.length > 0) {
          saving.refuse(...faults);
          return;
        }
        // The operation shows a refusal, and never rejects.
        save(send);
      }}
    >
      <TitleField {...fields} />
      {state === "draft" ? (
        <DraftOffer
          {...fields}
          examination={examination}
          offered={offered}
          onChoose={(test) => {
            setDraft({
              ...draft,
              chosen: test,
              settings: { ...settings, test: test.id, version: test.version },
            });
          }}
        />
      ) : null}
      {state === "closed" ? null : <WindowFields {...fields} />}
      <SettingsFields
        {...fields}
        examination={examination}
        offered={offered}
        scopes={scopes}
      />
    </SavedForm>
  );
}

/** The screen that changes the settings of the examination `id`. */
export function ChangeExamination({
  id,
  scopes,
}: {
  readonly id: string;
  readonly scopes: readonly Scope[];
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
          {state === "draft" ? null : <p>{words.changePurpose[state]}</p>}
        </>
      }
    >
      <Restorable draftKey={draftKey}>
        <ChangeForm
          examination={value}
          read={{ tag, renew }}
          draftKey={draftKey}
          scopes={scopes}
        />
      </Restorable>
    </Page>
  );
}
