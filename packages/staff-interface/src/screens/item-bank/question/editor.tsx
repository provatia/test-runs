/**
 * The screens on which a question is written and changed: its text and its
 * answers are asked for, and the rest is said with its default. A new one
 * stays in the browser until it is saved; a change is held by the page, and
 * is made after whatever version a colleague has saved since.
 */
import "./question.css";
import type { ListedContent, StoredQuestion } from "@provatia/platform-client";
import { type ReactNode, useMemo, useRef, useState } from "react";

import { useLoaded } from "../../../api/loading.ts";
import { useOperation } from "../../../api/operation.ts";
import { RefusalNotice } from "../../../api/refusal.tsx";
import { Button, Notice, Select } from "../../../components/index.ts";
import { useDrafts } from "../../../forms/draft-store.tsx";
import { Restorable, useSavedDraft } from "../../../forms/drafts.tsx";
import {
  itemBankStrings,
  questionStrings,
} from "../../../locales/part-strings.ts";
import { useStrings } from "../../../locales/localization.tsx";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import {
  leaveFrom,
  useNavigate,
  useQuery,
} from "../../../navigation/routing.tsx";
import { useToast } from "../../../toast.tsx";
import { fileUnder } from "../topic.tsx";
import { type Kind, PLAIN_KINDS } from "./answers/asked.ts";
import { withKind } from "./answers/kind-change.ts";
import { MoreKinds } from "./answers/more-kinds.tsx";
import {
  asChangeOf,
  changeKey,
  type Draft,
  draftOf,
  emptyDraft,
  faultsOf,
  likeOf,
  newQuestionAt,
  requestOf,
} from "./draft.ts";
import { type Missing, MissingSummary, QuestionFields } from "./form.tsx";
import { rememberLanguage, useFirstLanguage } from "./language-field.tsx";
import { useNamedPassage } from "./named-passage.ts";
import { NotChangedHere } from "./not-changed.tsx";

/** The identifier of the button that opens the preview. */
const PREVIEW = "preview";

/** What is chosen in the place of a kind to see the further ones. */
const MORE = "more";

/**
 * The choice of a kind, and beneath it the further kinds in the place of
 * `children` while they are looked at. They stand on the same screen, since
 * the arrow keys choose in a closed select as they pass.
 */
function KindChoice({
  kind,
  isSaving,
  onChange,
  children,
}: {
  readonly kind: Kind;
  /** Whether the question is on its way, and nothing of it is changed. */
  readonly isSaving: boolean;
  readonly onChange: (kind: Kind) => void;
  readonly children: ReactNode;
}): ReactNode {
  const words = questionStrings.useStrings();
  const { questionKinds: names } = itemBankStrings.useStrings();
  const field = useRef<HTMLDivElement>(null);
  const [isLooking, setIsLooking] = useState(false);
  const isPlain = (PLAIN_KINDS as readonly Kind[]).includes(kind);
  const offered: readonly Kind[] = isPlain
    ? PLAIN_KINDS
    : [...PLAIN_KINDS, kind];
  return (
    <>
      <div ref={field} inert={isSaving}>
        <Select<Kind | typeof MORE>
          label={words.kind}
          options={[
            ...offered.map((value) => ({ value, label: names[value] })),
            { value: MORE, label: words.moreKinds },
          ]}
          value={isLooking ? MORE : kind}
          {...(isLooking ? { description: words.moreKindsDescription } : {})}
          onChange={(chosen) => {
            setIsLooking(chosen === MORE);
            if (chosen !== MORE) {
              onChange(chosen);
            }
          }}
        />
      </div>
      {isLooking ? (
        <MoreKinds
          onChoose={(chosen) => {
            setIsLooking(false);
            onChange(chosen);
            field.current?.querySelector("select")?.focus();
          }}
        />
      ) : null}
      {/* They stay, as a file may be on its way to one of them. */}
      <div className="staff-form staff-question-fields" hidden={isLooking}>
        {children}
      </div>
    </>
  );
}

/** How a question is saved. */
const SAVING = {
  requestOf: (draft: Draft) => ({
    path:
      draft.changes === undefined
        ? "/v1/questions"
        : `/v1/questions/${draft.changes.item}/versions`,
    body: requestOf(draft) ?? {},
  }),
  asChangeOf,
};

/** The editor of the question kept under `draftKey`. */
function QuestionEditor({
  draftKey,
  initial,
  previewPath,
}: {
  readonly draftKey: string;
  /** The question as it starts. */
  readonly initial: Draft;
  /** The path of its preview. */
  readonly previewPath: string;
}): ReactNode {
  const words = questionStrings.useStrings();
  const [missing, setMissing] = useState<Missing>();
  const [isStoring, setIsStoring] = useState(false);
  const drafts = useDrafts();
  const saving = useOperation();
  const { draft, setDraft, isSaving, save } = useSavedDraft(
    draftKey,
    initial,
    saving,
    SAVING,
  );
  const navigate = useNavigate();
  const say = useToast();
  const { changes } = draft;
  const isNew = changes === undefined;
  const change = (changed: Partial<Draft>) => {
    setDraft((before) => ({ ...before, ...changed }));
  };

  /** Does `act` with a whole question, and says otherwise what is missing. */
  const whole = (press: Missing["press"], act: () => void) => {
    const faults = faultsOf(draft);
    saving.refuse();
    setMissing(faults.length === 0 ? undefined : { press, faults });
    if (faults.length === 0) {
      act();
    }
  };
  const showSaved = async (
    { id, version }: StoredQuestion,
    { topic, language, changes: changed }: Draft,
  ) => {
    // A question saved without its topic is whole, and sent again it would
    // be there twice: its own page takes the topic.
    const filed = initial.changes === undefined ? "" : initial.topic.trim();
    const isFiled =
      topic.trim() === filed || (await fileUnder(saving, id, topic));
    rememberLanguage(language);
    say(isFiled ? words.saved : words.savedWithoutTopic);
    navigate(
      changed === undefined || version === changed.version + 1
        ? `/item-bank/${id}`
        : `/item-bank/${id}?changed=${String(changed.version)}`,
    );
  };

  const fields = (
    <>
      <div className="staff-form" inert={isSaving}>
        <QuestionFields
          draft={draft}
          missing={missing}
          onChange={change}
          onStoring={setIsStoring}
        />
      </div>
      <RefusalNotice refusal={saving.refusal} />
      {isSaving ? <Notice>{words.saving}</Notice> : null}
      <div className="staff-actions staff-question-end">
        <p>{isNew ? words.kept : words.keptOfChange}</p>
        <Button
          id={PREVIEW}
          isDisabled={isStoring}
          onPress={() => {
            whole("preview", () => {
              // A change that changes nothing yet is previewed too.
              drafts.keep(draftKey, draft);
              leaveFrom(PREVIEW, previewPath);
            });
          }}
        >
          {words.preview}
        </Button>
        <Button
          variant="primary"
          isDisabled={isStoring}
          onPress={() => {
            whole("save", () => save(showSaved));
          }}
        >
          {isNew ? words.save : words.saveChange}
        </Button>
      </div>
    </>
  );
  return (
    <div className="staff-form">
      {missing === undefined ? null : (
        <MissingSummary
          said={(missing.press === "save" ? words.notSaved : words.notShown)(
            missing.faults.length,
          )}
          faults={missing.faults}
        />
      )}
      {isNew ? (
        <KindChoice
          kind={draft.kind}
          isSaving={isSaving}
          onChange={(kind) => {
            // What the kind before lacked says nothing of this one.
            setMissing(undefined);
            change(withKind(draft, kind));
          }}
        >
          {fields}
        </KindChoice>
      ) : (
        fields
      )}
    </div>
  );
}

/** The question an author starts from. */
function useEmptyDraft(): Draft {
  const { trueAndFalse } = questionStrings.useStrings();
  const language = useFirstLanguage();
  return useMemo(
    () => emptyDraft(language, trueAndFalse),
    [language, trueAndFalse],
  );
}

/** The editor of a question that starts as `startOf` has the one `stored`. */
function StartedFrom({
  stored,
  topic,
  startOf,
  ...editor
}: {
  readonly stored: StoredQuestion;
  /** The topic that is filed under. */
  readonly topic: string;
  readonly startOf: typeof draftOf;
  readonly draftKey: string;
  readonly previewPath: string;
}): ReactNode {
  const empty = useEmptyDraft();
  const initial = useMemo(
    () => startOf(stored, topic, empty),
    [startOf, stored, topic, empty],
  );
  return initial === undefined ? (
    <NotChangedHere />
  ) : (
    <Restorable key={editor.draftKey} draftKey={editor.draftKey}>
      <QuestionEditor {...editor} initial={initial} />
    </Restorable>
  );
}

/**
 * The page `title` of an editor that starts from the question `id`, once that
 * is read, under what `lead` says of its title.
 */
function FromQuestion({
  id,
  title,
  lead,
  ...started
}: {
  readonly id: string;
  readonly title: string;
  readonly lead?: (title: string) => string;
  readonly startOf: typeof draftOf;
  readonly draftKey: string;
  readonly previewPath: string;
}): ReactNode {
  const strings = useStrings();
  const named = encodeURIComponent(id);
  const content = useLoaded<ListedContent>(`/v1/content/${named}`);
  const stored = useLoaded<StoredQuestion>(`/v1/questions/${named}`);
  const parent = {
    to: `/item-bank/${id}`,
    title: content.value?.title ?? strings.areas.itemBank,
  };
  if (stored.refusal?.problem?.code === "question_not_editable") {
    return (
      <Page title={title} parent={parent}>
        <NotChangedHere problem={stored.refusal.problem} />
      </Page>
    );
  }
  return content.value === undefined || stored.value === undefined ? (
    <UnreadPage
      title={title}
      parent={parent}
      refusal={content.refusal ?? stored.refusal}
    />
  ) : (
    <Page
      title={title}
      parent={parent}
      lead={lead && <p>{lead(content.value.title)}</p>}
    >
      <StartedFrom
        {...started}
        stored={stored.value}
        topic={content.value.topic ?? ""}
      />
    </Page>
  );
}

/** The screen of a new question that starts empty, about the passage named. */
function EmptyQuestion({
  draftKey,
  previewPath,
}: {
  readonly draftKey: string;
  readonly previewPath: string;
}): ReactNode {
  const words = questionStrings.useStrings();
  const { passage, about, isUnread, refusal, parent } = useNamedPassage();
  const empty = useEmptyDraft();
  // Its files lie beside those of the passage, in whose root it is stored.
  const root = about?.root;
  const initial = useMemo(
    () => ({ ...empty, passage, root }),
    [empty, passage, root],
  );
  return isUnread ? (
    <UnreadPage title={words.title} parent={parent} refusal={refusal} />
  ) : (
    <Page title={words.title} parent={parent}>
      <Restorable key={draftKey} draftKey={draftKey}>
        <QuestionEditor
          draftKey={draftKey}
          initial={initial}
          previewPath={previewPath}
        />
      </Restorable>
    </Page>
  );
}

/**
 * The screen of a new question, whose address may name its passage, or the
 * question it starts as.
 */
export function NewQuestion(): ReactNode {
  const words = questionStrings.useStrings();
  const query = useQuery();
  const like = query.get("like");
  const { draftKey, previewPath } = newQuestionAt(query);
  return like === null ? (
    <EmptyQuestion draftKey={draftKey} previewPath={previewPath} />
  ) : (
    <FromQuestion
      id={like}
      title={words.title}
      lead={words.likeness}
      startOf={likeOf}
      draftKey={draftKey}
      previewPath={previewPath}
    />
  );
}

/** The screen that changes the question `id`. */
export function ChangedQuestion({ id }: { readonly id: string }): ReactNode {
  const words = questionStrings.useStrings();
  return (
    <FromQuestion
      id={id}
      title={words.changeTitle}
      startOf={draftOf}
      draftKey={changeKey(id)}
      previewPath={`/item-bank/${id}/revision/preview`}
    />
  );
}
