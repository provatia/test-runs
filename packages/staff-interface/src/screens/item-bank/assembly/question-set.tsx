/**
 * The screens that make a question set, items that several tests hold
 * together, and change one, which its next version then is.
 */
import type { QuestionSetVersion } from "@provatia/platform-client";
import { type ReactNode, useCallback, useMemo, useState } from "react";

import { useLoaded } from "../../../api/loading.ts";
import { useOperation } from "../../../api/operation.ts";
import { type FieldRules, RefusalNotice } from "../../../api/refusal.tsx";
import { Button, Notice, TextField } from "../../../components/index.ts";
import { Restorable, useSavedDraft } from "../../../forms/drafts.tsx";
import { Details, useRefusalFocus } from "../../../forms/form.tsx";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import { itemBankStrings } from "../../../locales/part-strings.ts";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import { useNavigate } from "../../../navigation/routing.tsx";
import { useToast } from "../../../toast.tsx";
import { type Contents, useListed } from "../listed.ts";
import { hasUnreadFormula } from "../question/words.ts";
import { savedPage } from "../saved-page.ts";
import { useContents } from "./contents.ts";
import {
  asChangeOf,
  type Change,
  changed,
  type Draft,
  draftOfSet,
  sectionOf,
  type StoredVersion,
} from "./draft.ts";
import { GivenFields } from "./given.tsx";
import { InstructionsField } from "./instructions.tsx";
import { ItemsEditor, useItemMoves } from "./items.tsx";
import { NO_MEMBERS, refusedMembers, refusedPointers } from "./refused.ts";
import { questionSetOf, sectionOfStored } from "./request.ts";
import { saidOfSection } from "./said.ts";

/** The key under which a new question set is kept while it is not sent. */
const NEW = "question set";

/** The items of a new set, none of which is read before it is found. */
const NO_ITEMS: Contents = new Map();

/** The pointer in a request of a test of what {@link draftOfSet} makes. */
const SECTION = "/parts/0/sections/0";

/** How a question set is saved. */
const SAVING = {
  requestOf: (draft: Draft) => ({
    path:
      draft.changes === undefined
        ? "/v1/question-sets"
        : `/v1/question-sets/${draft.changes.content}/versions`,
    body: draft.sections.map(questionSetOf)[0] ?? {},
  }),
  asChangeOf,
};

/** The editor of the question set kept under `draftKey`. */
function QuestionSetEditor({
  draftKey,
  initial,
  known,
  submitLabel,
}: {
  readonly draftKey: string;
  /** The set the author starts from, as {@link draftOfSet} gives it. */
  readonly initial: Draft;
  /** The items of it, as the item bank lists them. */
  readonly known: Contents;
  readonly submitLabel: string;
}): ReactNode {
  const { assembly, questionSet: words } = itemBankStrings.useStrings();
  const language = useLanguage();
  const [wasOpened, setWasOpened] = useState(false);
  const saving = useOperation();
  const { draft, setDraft, isSaving, save } = useSavedDraft(
    draftKey,
    initial,
    saving,
    SAVING,
  );
  const change = useCallback(
    (made: Change) => setDraft((before) => changed(before, made)),
    [setDraft],
  );
  const [sent, setSent] = useState<Draft>();
  const navigate = useNavigate();
  const say = useToast();
  const { refusal } = saving;
  const fields = useRefusalFocus<HTMLDivElement>(refusal);
  const { changes } = draft;
  const [section] = draft.sections;
  const items = section?.items;
  const ids = useMemo(() => items?.map(({ item }) => item) ?? [], [items]);
  const taken = useMemo(() => new Set(ids), [ids]);
  const { contents, isOpening, refusal: unread, add } = useContents(ids, known);
  const typed = section?.title.trim() ?? "";
  const name = typed === "" ? words.unnamed : typed;
  const sectionNames = useMemo(() => [{ name, isQuestionSet: false }], [name]);
  const { arrivalIn, moveItem } = useItemMoves(
    draft.sections,
    sectionNames,
    change,
  );
  const pointers = useMemo(() => refusedPointers(refusal), [refusal]);
  const refused = useMemo(
    () =>
      refusedMembers(
        pointers.map((pointer) => SECTION + pointer),
        sent,
      ),
    [pointers, sent],
  );
  if (section === undefined || isOpening) {
    return null;
  }
  const members = refused.get(section.key) ?? NO_MEMBERS;
  // Each field and each item shows what is refused of it.
  const rules: FieldRules = Object.fromEntries(
    pointers.map((pointer) => [pointer, ""]),
  );
  const settings = (value: Partial<typeof section>) => {
    change({ kind: "section", section: section.key, settings: value });
  };
  const showSaved = (
    { id, version }: StoredVersion,
    { changes: changed }: Draft,
  ) => {
    say(words.saved);
    navigate(savedPage(id, version, changed?.version));
  };
  return (
    <div ref={fields} className="staff-section">
      {changes === undefined ? null : (
        <p className="staff-lead">{assembly.revisePurpose(changes.version)}</p>
      )}
      <RefusalNotice refusal={unread} />
      <div className="staff-section" inert={isSaving}>
        <div className="staff-form">
          <TextField
            label={words.title}
            description={assembly.sectionTitleDescription}
            name="title"
            autoComplete="off"
            isRequired
            value={section.title}
            onChange={(title) => settings({ title })}
            {...(members.includes("title")
              ? { errorMessage: assembly.rules.title }
              : {})}
          />
        </div>
        <h2>{words.itsQuestions}</h2>
        <ItemsEditor
          sectionKey={section.key}
          items={section.items}
          level={3}
          index={0}
          sectionNames={sectionNames}
          contents={contents}
          taken={taken}
          refused={refused}
          refusedText={
            members.includes("items") ? words.rules.items : undefined
          }
          refusal={refusal}
          arrival={arrivalIn(section.key)}
          onChange={change}
          onFound={add}
          onItemMoved={moveItem}
        />
        <Details
          label={assembly.itemSettings}
          value={saidOfSection(section, true, draft, assembly, language)}
          refusal={refusal}
          onOpen={() => setWasOpened(true)}
        >
          <GivenFields
            section={section}
            name="set"
            rule={words.rules.select}
            members={members}
            onChange={settings}
          />
          <InstructionsField
            value={section.instructions}
            description={words.instructions}
            isRefused={members.includes("instructions")}
            wasOpened={wasOpened}
            onChange={(instructions) => settings({ instructions })}
          />
        </Details>
      </div>
      <RefusalNotice refusal={refusal} rules={rules} />
      {isSaving ? <Notice>{assembly.sending}</Notice> : null}
      <Button
        variant="primary"
        onPress={() => {
          setSent(draft);
          if (hasUnreadFormula(section.instructions)) {
            saving.refuse("/instructions");
          } else {
            save(showSaved);
          }
        }}
      >
        {submitLabel}
      </Button>
    </div>
  );
}

/** The screen that makes a question set. */
export function NewQuestionSet(): ReactNode {
  const strings = useStrings();
  const { questionSet: words } = itemBankStrings.useStrings();
  const initial = useMemo(() => draftOfSet(sectionOf([])), []);
  return (
    <Page
      title={words.make}
      parent={{ to: "/item-bank", title: strings.areas.itemBank }}
      lead={<p>{words.purpose}</p>}
    >
      <Restorable draftKey={NEW}>
        <QuestionSetEditor
          draftKey={NEW}
          initial={initial}
          known={NO_ITEMS}
          submitLabel={words.save}
        />
      </Restorable>
    </Page>
  );
}

/** The screen that changes the question set `id`. */
export function ChangedQuestionSet({ id }: { readonly id: string }): ReactNode {
  const strings = useStrings();
  const { assembly } = itemBankStrings.useStrings();
  const draftKey = `revision ${id}`;
  const path = `/v1/question-sets/${id}`;
  const { value: stored, refusal } = useLoaded<QuestionSetVersion>(path);
  const items = useListed(stored?.question_set.items.map(({ item }) => item));
  const initial = useMemo(
    () =>
      stored && {
        ...draftOfSet(sectionOfStored(stored.question_set)),
        changes: { content: id, version: stored.version },
      },
    [id, stored],
  );
  const parent = {
    to: `/item-bank/${id}`,
    title: stored?.question_set.title ?? strings.areas.itemBank,
  };
  return stored === undefined ||
    initial === undefined ||
    items.value === undefined ? (
    <UnreadPage
      title={assembly.revise}
      parent={parent}
      refusal={refusal ?? items.refusal}
    />
  ) : (
    <Page
      title={assembly.reviseTitle(stored.question_set.title)}
      parent={parent}
    >
      <Restorable draftKey={draftKey}>
        <QuestionSetEditor
          draftKey={draftKey}
          initial={initial}
          known={items.value}
          submitLabel={assembly.submitRevision(stored.version + 1)}
        />
      </Restorable>
    </Page>
  );
}
