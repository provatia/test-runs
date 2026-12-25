/**
 * The screens that assemble a test of items of the item bank, and change a
 * test, whose next version it then is.
 */
import type {
  AssembledTest,
  ItemsOfAssembly,
  ListedContent,
} from "@provatia/platform-client";
import { type ReactNode, useMemo } from "react";

import { useLoaded } from "../../../api/loading.ts";
import { RefusalNotice } from "../../../api/refusal.tsx";
import { Restorable } from "../../../forms/drafts.tsx";
import { useStrings } from "../../../locales/localization.tsx";
import { itemBankStrings } from "../../../locales/part-strings.ts";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import { useQuery } from "../../../navigation/routing.tsx";
import { ExchangedQuestions } from "../exchange.tsx";
import { type Draft, newDraft, sectionOf, sectionOfSet } from "./draft.ts";
import { AssemblyEditor } from "./editor.tsx";
import { draftOf } from "./request.ts";

/** What a new test holds before anything is found for it. */
const NOTHING: readonly ListedContent[] = [];

/** The key under which a new test is kept while it is not sent. */
const NEW = "assembly";

/** The editor of a new test, which starts with the content `contents`. */
function NewTestEditor({
  draftKey,
  contents,
}: {
  readonly draftKey: string;
  /** Items, or a question set in the place of the section. */
  readonly contents: readonly ListedContent[];
}): ReactNode {
  const { assembly: words } = itemBankStrings.useStrings();
  const initial = useMemo<Draft>(() => {
    const [first] = contents;
    return newDraft(words.proposed, [
      first?.kind === "section"
        ? sectionOfSet({ id: first.id, version: undefined }, first.title)
        : sectionOf(contents.map(({ id }) => id)),
    ]);
  }, [words.proposed, contents]);
  return (
    <Restorable draftKey={draftKey}>
      <AssemblyEditor
        draftKey={draftKey}
        initial={initial}
        known={contents}
        submitLabel={words.submitNew}
      />
    </Restorable>
  );
}

/** The editor of a new test that holds the content object `id`. */
function NewTestOf({ id }: { readonly id: string }): ReactNode {
  const { value: content, refusal } = useLoaded<ListedContent>(
    `/v1/content/${id}`,
  );
  const contents = useMemo(
    () => (content === undefined ? NOTHING : [content]),
    [content],
  );
  // A test begun without it, or with another, stays as it is.
  return content === undefined ? (
    <RefusalNotice refusal={refusal} />
  ) : (
    <NewTestEditor draftKey={`${NEW} ${id}`} contents={contents} />
  );
}

/**
 * The screen that assembles a new test, whose address may name an item or a
 * question set for it to start with.
 */
export function NewAssembly(): ReactNode {
  const strings = useStrings();
  const { assembly: words } = itemBankStrings.useStrings();
  const query = useQuery();
  const held = query.get("item") ?? query.get("question_set");
  return (
    <Page
      title={words.assemble}
      parent={{ to: "/item-bank", title: strings.areas.itemBank }}
      lead={<p>{words.purpose}</p>}
    >
      {held === null ? (
        <NewTestEditor draftKey={NEW} contents={NOTHING} />
      ) : (
        <NewTestOf key={held} id={held} />
      )}
    </Page>
  );
}

/**
 * The screen that changes the test `id`: its assembly, or, where it has none,
 * its questions alone.
 */
export function ChangedTest({ id }: { readonly id: string }): ReactNode {
  const strings = useStrings();
  const { assembly: words } = itemBankStrings.useStrings();
  const draftKey = `revision ${id}`;
  const loaded = useLoaded<AssembledTest>(`/v1/tests/${id}/assembly`);
  const named = useLoaded<ItemsOfAssembly>(`/v1/tests/${id}/assembly/items`);
  const test = loaded.value;
  const sets = named.value?.question_sets;
  const initial = useMemo(
    () =>
      test === undefined || sets === undefined
        ? undefined
        : {
            ...draftOf(
              test.assembly,
              words.proposed,
              new Map(sets.map(({ id, title }) => [id, title])),
            ),
            changes: { content: id, version: test.version },
          },
    [id, test, sets, words.proposed],
  );
  const known = useMemo(
    () =>
      named.value === undefined
        ? NOTHING
        : [...named.value.items, ...named.value.question_sets],
    [named.value],
  );
  const parent = {
    to: `/item-bank/${id}`,
    title: test?.assembly.title ?? strings.areas.itemBank,
  };
  if (loaded.refusal?.problem?.code === "test_not_assembled") {
    return <ExchangedQuestions id={id} />;
  }
  return test === undefined ||
    initial === undefined ||
    named.value === undefined ? (
    <UnreadPage
      title={words.revise}
      parent={parent}
      refusal={loaded.refusal ?? named.refusal}
    />
  ) : (
    <Page title={words.reviseTitle(test.assembly.title)} parent={parent}>
      <Restorable draftKey={draftKey}>
        <AssemblyEditor
          draftKey={draftKey}
          initial={initial}
          known={known}
          submitLabel={words.submitRevision(test.version + 1)}
        />
      </Restorable>
    </Page>
  );
}
