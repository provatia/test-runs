/**
 * The assembly of a test as an author edits it: its title, its time, its
 * sections in their order, and its settings, sent as a new test or as the
 * next version of one.
 */
import type { ListedContent } from "@provatia/platform-client";
import {
  type ReactNode,
  useCallback,
  useDeferredValue,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";

import { useOperation } from "../../../api/operation.ts";
import {
  errorAt,
  type FieldRules,
  RefusalNotice,
  RefusedGroup,
} from "../../../api/refusal.tsx";
import {
  Button,
  Notice,
  OrderedList,
  TextField,
} from "../../../components/index.ts";
import { useSavedDraft } from "../../../forms/drafts.tsx";
import { useRefusalFocus } from "../../../forms/form.tsx";
import { UnequalPapers } from "../../../forms/unequal-papers.tsx";
import { useStrings } from "../../../locales/localization.tsx";
import { itemBankStrings } from "../../../locales/part-strings.ts";
import { useNavigate } from "../../../navigation/routing.tsx";
import { useStableCallback } from "../../../stable-callback.ts";
import { useToast } from "../../../toast.tsx";
import { SetPicker } from "../picking/set-picker.tsx";
import { itemsPath, useContents, useItemsOfSets } from "./contents.ts";
import {
  asChangeOf,
  type Change,
  changed,
  type Draft,
  type DraftItem,
  type DraftSection,
  type Place,
  type SectionName,
  type StoredVersion,
} from "./draft.ts";
import type { Arrival } from "./items.tsx";
import { paperPointsOf } from "./paper-points.ts";
import { hasNoField, refusedMembers, refusedPointers } from "./refused.ts";
import { assemblyOf } from "./request.ts";
import { SectionEditor, titleField } from "./section.tsx";
import { TestSettings } from "./test-settings.tsx";

/** How an assembly is saved. */
const SAVING = {
  requestOf: (draft: Draft) => ({
    path:
      draft.changes === undefined
        ? "/v1/tests"
        : `/v1/tests/${draft.changes.content}/versions`,
    body: assemblyOf(draft),
  }),
  asChangeOf,
};

/** The editor of an assembly. */
export function AssemblyEditor({
  draftKey,
  initial,
  known,
  submitLabel,
}: {
  /** The key the draft is kept under while it is not sent. */
  readonly draftKey: string;
  /** The assembly the author starts from. */
  readonly initial: Draft;
  /** The items of it, as the item bank lists them. */
  readonly known: readonly ListedContent[];
  readonly submitLabel: string;
}): ReactNode {
  const strings = useStrings();
  const { assembly: words, questionSet } = itemBankStrings.useStrings();
  const sending = useOperation();
  const { draft, setDraft, isSaving, save } = useSavedDraft(
    draftKey,
    initial,
    sending,
    SAVING,
  );
  const change = useCallback(
    (made: Change) => setDraft((before) => changed(before, made)),
    [setDraft],
  );
  const [sent, setSent] = useState<Draft>();
  const [arrival, setArrival] = useState<
    Arrival & { readonly section: string }
  >();
  const navigate = useNavigate();
  const say = useToast();
  const fields = useRefusalFocus<HTMLDivElement>(sending.refusal);
  const heading = useRef<HTMLHeadingElement>(null);
  const { sections, changes } = draft;
  const isOfMany = sections.length > 1;
  const [isPickingSet, setIsPickingSet] = useState(false);
  // The title of a section that was added takes the focus.
  const isAdded = useRef(false);
  useLayoutEffect(() => {
    if (isAdded.current) {
      isAdded.current = false;
      fields.current
        ?.querySelector<HTMLElement>(
          `[name="${titleField(sections.length - 1)}"]`,
        )
        ?.focus();
    }
  }, [fields, sections.length]);

  const ids = useMemo(
    () => sections.flatMap((section) => section.items.map((each) => each.item)),
    [sections],
  );
  const sets = useMemo(
    () => sections.flatMap(({ questionSet }) => questionSet ?? []),
    [sections],
  );
  const named = useMemo(
    () => [...ids, ...sets.map(({ id }) => id)],
    [ids, sets],
  );
  const taken = useMemo(() => new Set(named), [named]);
  const { contents, add } = useContents(named, known);
  const itemsOfSets = useItemsOfSets(sets, add);
  const held = [
    ...ids,
    ...sets.flatMap((set) => itemsOfSets.get(itemsPath(set)) ?? []),
  ];
  // The names of the sections stand in every item's form, so they follow
  // what is typed once the browser has time for it.
  const typedNames = sections.map((section, index): SectionName => ({
    name:
      section.title.trim() ||
      (isOfMany ? words.sectionNumber(index + 1) : words.thisTest),
    isQuestionSet: section.questionSet !== undefined,
  }));
  const joinedNames = useDeferredValue(JSON.stringify(typedNames));
  const sectionNames = useMemo(
    () => JSON.parse(joinedNames) as readonly SectionName[],
    [joinedNames],
  );
  const { refusal } = sending;
  const inLists = useMemo(
    () =>
      refusedPointers(refusal).filter((pointer) =>
        pointer.startsWith("/parts/"),
      ),
    [refusal],
  );
  const refused = useMemo(() => refusedMembers(inLists, sent), [inLists, sent]);
  const rules: FieldRules = {
    ...words.rules.settings,
    ...(draft.scale === "out_of_100"
      ? { "/pass_score": words.rules.passScoreOutOf100 }
      : {}),
    ...strings.problems,
    // Each section and item shows what is refused of it.
    ...Object.fromEntries(
      inLists
        .filter((pointer) => !hasNoField(pointer))
        .map((pointer) => [pointer, ""]),
    ),
  };
  // What the kernel finds wrong in the document of the test.
  const faults = (refusal?.problem?.errors ?? []).flatMap((entry) =>
    "file" in entry ? [entry.detail] : [],
  );
  const isListRefused = errorAt(refusal, rules, "/parts");

  const moveItem = useStableCallback(
    (item: DraftItem, name: string, to: Place) => {
      const target = sections[to.section];
      if (target === undefined) {
        return;
      }
      const others = target.items.filter(({ key }) => key !== item.key);
      const place = Math.min(to.item, others.length);
      change({ kind: "move item", item: item.key, to });
      setArrival({
        section: target.key,
        place,
        text: words.movedToSection(
          name,
          place + 1,
          target.title.trim() || words.sectionNumber(to.section + 1),
        ),
      });
    },
  );
  const removeSection = useStableCallback(
    (section: DraftSection, at: number) => {
      say(words.removed(sectionNames[at]?.name ?? ""), () => {
        change({ kind: "return section", section, at });
      });
      change({ kind: "remove section", section: section.key });
      // What was removed went with the button that removed it.
      heading.current?.focus();
    },
  );

  const showSaved = (
    { id, version }: StoredVersion,
    { changes: changed }: Draft,
  ) => {
    if (changed !== undefined && version !== changed.version + 1) {
      say(words.savedAfter(version));
    }
    navigate(`/item-bank/${id}/versions/${String(version)}`);
  };

  const settings = (value: Partial<Omit<Draft, "sections">>) => {
    change({ kind: "settings", settings: value });
  };
  const unequal =
    draft.scale === "points" ? paperPointsOf(sections, contents) : undefined;

  return (
    <div ref={fields} className="staff-section">
      {changes === undefined ? null : (
        <p className="staff-lead">{words.revisePurpose(changes.version)}</p>
      )}
      <div className="staff-section" inert={isSaving}>
        <div className="staff-form">
          <TextField
            label={words.title}
            name="title"
            autoComplete="off"
            isRequired
            value={draft.title}
            onChange={(title) => settings({ title })}
            {...errorAt(refusal, rules, "/title")}
          />
          <TextField
            label={words.timeLimit}
            description={words.timeLimitDescription}
            name="time_limit"
            autoComplete="off"
            value={draft.timeLimit}
            onChange={(timeLimit) => settings({ timeLimit })}
            {...errorAt(refusal, rules, "/time_limit_seconds")}
          />
        </div>
        <h2 ref={heading} tabIndex={-1}>
          {isOfMany ? words.sections : words.questions}
        </h2>
        {isListRefused.errorMessage === undefined ? null : (
          <RefusedGroup>{isListRefused.errorMessage}</RefusedGroup>
        )}
        <OrderedList<DraftSection>
          label={words.sections}
          items={sections}
          itemKey={({ key }) => key}
          itemName={(section) =>
            sectionNames[sections.indexOf(section)]?.name ?? section.title
          }
          heading={(_, index) =>
            isOfMany ? <h3>{words.sectionNumber(index + 1)}</h3> : null
          }
          moveUpLabel={strings.order.moveUp}
          moveDownLabel={strings.order.moveDown}
          movedText={strings.order.movedTo}
          onMove={(from, to) => change({ kind: "move section", from, to })}
        >
          {(section, index) => (
            <SectionEditor
              section={section}
              index={index}
              isOfMany={isOfMany}
              explanations={draft.explanations}
              sectionNames={sectionNames}
              contents={contents}
              taken={taken}
              refused={refused}
              refusal={refusal}
              arrival={arrival?.section === section.key ? arrival : undefined}
              onChange={change}
              onFound={add}
              onItemMoved={moveItem}
              onRemove={removeSection}
            />
          )}
        </OrderedList>
        <div className="staff-actions">
          <Button
            onPress={() => {
              isAdded.current = true;
              change({ kind: "add section" });
            }}
          >
            {words.addSection}
          </Button>
          <Button onPress={() => setIsPickingSet(!isPickingSet)}>
            {isPickingSet ? words.stopAdding : questionSet.add}
          </Button>
        </div>
        {isPickingSet ? (
          <SetPicker
            taken={taken}
            onAdd={(set) => {
              add([set]);
              change({
                kind: "add question set",
                set: set.id,
                title: set.title,
              });
              setIsPickingSet(false);
              say(words.added(set.title));
            }}
          />
        ) : null}
        <TestSettings
          draft={draft}
          items={held}
          contents={contents}
          refusal={refusal}
          rules={rules}
          onChange={settings}
        />
        {unequal === undefined ? null : (
          <UnequalPapers points={unequal}>
            <Button
              onPress={() => {
                settings({ scale: "out_of_100" });
                // The notice goes with the button pressed.
                heading.current?.focus();
              }}
            >
              {strings.unequalPapers.even}
            </Button>
          </UnequalPapers>
        )}
      </div>
      <p>{words.summary(sections.length, held.length)}</p>
      <RefusalNotice refusal={refusal} rules={rules} />
      {faults.length === 0 ? null : (
        <ul lang="en">
          {faults.map((fault) => (
            <li key={fault}>{fault}</li>
          ))}
        </ul>
      )}
      {isSaving ? <Notice>{words.sending}</Notice> : null}
      <Button
        variant="primary"
        onPress={() => {
          setSent(draft);
          save(showSaved);
        }}
      >
        {submitLabel}
      </Button>
    </div>
  );
}
