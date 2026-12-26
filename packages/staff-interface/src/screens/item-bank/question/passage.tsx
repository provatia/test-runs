/**
 * The screens on which a passage, a text that several questions are about, is
 * written and changed, by the rules of a question.
 */
import "./question.css";
import type { Passage, Sound, StoredPassage } from "@provatia/platform-client";
import { directionOf } from "@provatia/player-components/direction";
import { type ReactNode, useMemo, useRef, useState } from "react";

import { useLoaded } from "../../../api/loading.ts";
import { useOperation } from "../../../api/operation.ts";
import { RefusalNotice } from "../../../api/refusal.tsx";
import { Button, Notice, TextField } from "../../../components/index.ts";
import { Restorable, useSavedDraft } from "../../../forms/drafts.tsx";
import { useStrings } from "../../../locales/localization.tsx";
import { questionStrings } from "../../../locales/part-strings.ts";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import { useNavigate } from "../../../navigation/routing.tsx";
import { useToast } from "../../../toast.tsx";
import { aidFaults, aidMembers, type Aids, aidsOf, NO_AIDS } from "./aids.ts";
import { AidsOf } from "./aids-fields.tsx";
import { type Fault, isTooLong, placeOf } from "./answers/asked.ts";
import { soundsOf, statedSounds, textFaults } from "./answers/texts.ts";
import { changeKey } from "./draft.ts";
import { faultsIn } from "./faults.ts";
import { FilesOf } from "./files.tsx";
import { MissingSummary } from "./form.tsx";
import {
  LanguageField,
  rememberLanguage,
  useFirstLanguage,
} from "./language-field.tsx";
import { NotChangedHere } from "./not-changed.tsx";
import type { PlacesHandle } from "./text/text-editor.tsx";
import { TextFields } from "./text-fields.tsx";

/** The key under which a new passage is kept while it is not saved. */
const NEW_PASSAGE = "passage";

/** A passage as it is written. */
interface Draft {
  readonly passage: Passage & { readonly language: string };
  readonly sounds: readonly Sound[];
  readonly aids: Aids;
  /** The root of its files, once it has one. */
  readonly root?: string;
  /** The path of its document in the root. */
  readonly path: string;
  /** The passage it changes, with the version that was read. */
  readonly changes?: { readonly passage: string; readonly version: number };
}

/** What `draft` lacks, in the order of the screen. */
function faultsOf({
  passage: { title, text },
  sounds,
  aids,
}: Draft): readonly Fault[] {
  return [
    ...(title.trim() === ""
      ? [{ kind: "title", at: placeOf("title") } as const]
      : isTooLong(title)
        ? [{ kind: "long", at: placeOf("title") } as const]
        : []),
    ...textFaults(text, soundsOf(text, sounds), placeOf),
    ...aidFaults(text, aids, placeOf),
  ];
}

/** What the API is asked to save of `draft`. */
function requestOf({
  passage: { title, language, text },
  sounds,
  aids,
  root,
  changes,
}: Draft): object {
  const played = statedSounds(text, sounds);
  return {
    title: title.trim(),
    language,
    text,
    ...(played.length === 0 ? {} : { sounds: played }),
    ...aidMembers({ text }, aids),
    ...(changes === undefined
      ? root !== undefined && { root }
      : { version: changes.version }),
  };
}

/** How a passage is saved. */
const SAVING = {
  requestOf: (draft: Draft) => ({
    path:
      draft.changes === undefined
        ? "/v1/passages"
        : `/v1/passages/${draft.changes.passage}/versions`,
    body: requestOf(draft),
  }),
  asChangeOf: (
    draft: Draft,
    { id: passage, version, root, path }: StoredPassage,
  ): Draft => ({ ...draft, root, path, changes: { passage, version } }),
};

/** The editor of the passage kept under `draftKey`. */
function PassageEditor({
  draftKey,
  initial,
}: {
  readonly draftKey: string;
  /** The passage as it starts. */
  readonly initial: Draft;
}): ReactNode {
  const words = questionStrings.useStrings();
  const [missing, setMissing] = useState<readonly Fault[]>();
  const [isStoring, setIsStoring] = useState(false);
  const saving = useOperation();
  const { draft, setDraft, isSaving, save } = useSavedDraft(
    draftKey,
    initial,
    saving,
    SAVING,
  );
  const navigate = useNavigate();
  const say = useToast();
  const { passage, sounds, aids, root, path, changes } = draft;
  const { title, language, text } = passage;
  const isNew = changes === undefined;
  const handle = useRef<PlacesHandle>(null);
  const faults = faultsIn(missing, words);
  const change = (changed: Partial<Passage>) => {
    setDraft((before) => ({
      ...before,
      passage: { ...before.passage, ...changed },
    }));
  };
  const showSaved = (
    { id, version }: StoredPassage,
    { passage: { language: written }, changes: changed }: Draft,
  ) => {
    rememberLanguage(written);
    say(words.passage.saved);
    navigate(
      changed === undefined || version === changed.version + 1
        ? `/item-bank/${id}`
        : `/item-bank/${id}?changed=${String(changed.version)}`,
    );
  };
  return (
    <div className="staff-form">
      {missing === undefined ? null : (
        <MissingSummary
          said={words.passage.notSaved(missing.length)}
          faults={missing}
        />
      )}
      <div className="staff-form" inert={isSaving}>
        <div id={placeOf("title")}>
          <TextField
            label={words.passage.title}
            description={words.passage.titleDescription}
            autoComplete="off"
            lang={language}
            dir={directionOf(language)}
            value={title}
            onChange={(typed) => change({ title: typed })}
            {...faults.at(placeOf("title"))}
          />
        </div>
        <FilesOf
          root={root}
          path={path}
          onRoot={(made) => setDraft((before) => ({ ...before, root: made }))}
          onStoring={setIsStoring}
        >
          <AidsOf
            aids={aids}
            onChange={(changed) => {
              setDraft((before) => ({ ...before, aids: changed }));
            }}
          >
            <TextFields
              label={words.passage.one}
              rule={words.passage.textRule}
              text={text}
              onText={(changed) => change({ text: changed })}
              language={language}
              sounds={sounds}
              onSounds={(changed) => {
                setDraft((before) => ({ ...before, sounds: changed }));
              }}
              arePlayed={false}
              place={placeOf}
              faults={faults}
              prefix=""
              handle={handle}
            />
          </AidsOf>
        </FilesOf>
        <div>
          <LanguageField
            value={language}
            onChange={(chosen) => change({ language: chosen })}
          />
        </div>
      </div>
      <RefusalNotice refusal={saving.refusal} />
      {isSaving ? <Notice>{words.saving}</Notice> : null}
      <div className="staff-actions staff-question-end">
        <p>{isNew ? words.kept : words.keptOfChange}</p>
        <Button
          variant="primary"
          isDisabled={isStoring}
          onPress={() => {
            const lacking = faultsOf(draft);
            saving.refuse();
            setMissing(lacking.length === 0 ? undefined : lacking);
            if (lacking.length === 0) {
              save(showSaved);
            }
          }}
        >
          {isNew ? words.passage.save : words.saveChange}
        </Button>
      </div>
    </div>
  );
}

/** The screen of a new passage. */
export function NewPassage(): ReactNode {
  const strings = useStrings();
  const words = questionStrings.useStrings().passage;
  const language = useFirstLanguage();
  const initial = useMemo<Draft>(
    () => ({
      passage: { title: "", language, text: "" },
      sounds: [],
      aids: NO_AIDS,
      path: "",
    }),
    [language],
  );
  return (
    <Page
      title={words.newTitle}
      parent={{ to: "/item-bank", title: strings.areas.itemBank }}
      lead={<p>{words.purpose}</p>}
    >
      <Restorable draftKey={NEW_PASSAGE}>
        <PassageEditor draftKey={NEW_PASSAGE} initial={initial} />
      </Restorable>
    </Page>
  );
}

/** The screen that changes the passage `id`. */
export function ChangedPassage({ id }: { readonly id: string }): ReactNode {
  const strings = useStrings();
  const words = questionStrings.useStrings().passage;
  const { value: stored, refusal } = useLoaded<StoredPassage>(
    `/v1/passages/${id}`,
  );
  const language = useFirstLanguage();
  const initial = useMemo<Draft | undefined>(
    () =>
      stored && {
        // An imported stimulus may lack one, which its author adds.
        passage: { language, ...stored.passage },
        sounds: stored.passage.sounds ?? [],
        aids: aidsOf(stored.passage),
        root: stored.root,
        path: stored.path,
        changes: { passage: id, version: stored.version },
      },
    [stored, id, language],
  );
  const draftKey = changeKey(id);
  const parent = {
    to: `/item-bank/${id}`,
    title: stored?.passage.title ?? strings.areas.itemBank,
  };
  if (refusal?.problem?.code === "question_not_editable") {
    return (
      <Page title={words.changeTitle} parent={parent}>
        <NotChangedHere problem={refusal.problem} />
      </Page>
    );
  }
  return initial === undefined ? (
    <UnreadPage title={words.changeTitle} parent={parent} refusal={refusal} />
  ) : (
    <Page title={words.changeTitle} parent={parent}>
      <Restorable draftKey={draftKey}>
        <PassageEditor draftKey={draftKey} initial={initial} />
      </Restorable>
    </Page>
  );
}
