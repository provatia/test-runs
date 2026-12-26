/**
 * The screens that assemble a test of items of the item bank, and change a
 * test, whose next version it then is.
 */
import type { AssembledTest, ListedContent } from "@provatia/platform-client";
import { type ReactNode, useMemo } from "react";

import { useLoaded } from "../../../api/loading.ts";
import { RefusalNotice } from "../../../api/refusal.tsx";
import { Restorable } from "../../../forms/drafts.tsx";
import { useStrings } from "../../../locales/localization.tsx";
import { itemBankStrings } from "../../../locales/part-strings.ts";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import { useQuery } from "../../../navigation/routing.tsx";
import { ExchangedQuestions } from "../exchange.tsx";
import { contentsOf, useListed } from "../listed.ts";
import { type Draft, newDraft, sectionOf, sectionOfSet } from "./draft.ts";
import { AssemblyEditor } from "./editor.tsx";
import { draftOf } from "./request.ts";

/** The key under which a new test is kept while it is not sent. */
const NEW = "assembly";

/** The editor of a new test, which starts with `content`, if with any. */
function NewTestEditor({
  draftKey,
  content,
}: {
  readonly draftKey: string;
  /** An item, or a question set in the place of the section. */
  readonly content?: ListedContent;
}): ReactNode {
  const { assembly: words } = itemBankStrings.useStrings();
  const initial = useMemo<Draft>(
    () =>
      newDraft(words.proposed, [
        content?.kind === "section"
          ? sectionOfSet({ id: content.id, version: undefined }, content.title)
          : sectionOf(content === undefined ? [] : [content.id]),
      ]),
    [words.proposed, content],
  );
  return (
    <Restorable draftKey={draftKey}>
      <AssemblyEditor
        draftKey={draftKey}
        initial={initial}
        known={new Map(content && [[content.id, content]])}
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
  // A test begun without it, or with another, stays as it is.
  return content === undefined ? (
    <RefusalNotice refusal={refusal} />
  ) : (
    <NewTestEditor draftKey={`${NEW} ${id}`} content={content} />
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
        <NewTestEditor draftKey={NEW} />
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
  const test = loaded.value;
  const { value: contents, refusal: unread } = useListed(
    test && contentsOf(test.assembly),
  );
  const initial = useMemo(
    () =>
      test &&
      contents && {
        ...draftOf(test.assembly, words.proposed, contents),
        changes: { content: id, version: test.version },
      },
    [id, test, contents, words.proposed],
  );
  const parent = {
    to: `/item-bank/${id}`,
    title: test?.assembly.title ?? strings.areas.itemBank,
  };
  if (loaded.refusal?.problem?.code === "test_not_assembled") {
    return <ExchangedQuestions id={id} />;
  }
  return test === undefined ||
    contents === undefined ||
    initial === undefined ? (
    <UnreadPage
      title={words.revise}
      parent={parent}
      refusal={loaded.refusal ?? unread}
    />
  ) : (
    <Page title={words.reviseTitle(test.assembly.title)} parent={parent}>
      <Restorable draftKey={draftKey}>
        <AssemblyEditor
          draftKey={draftKey}
          initial={initial}
          known={contents}
          submitLabel={words.submitRevision(test.version + 1)}
        />
      </Restorable>
    </Page>
  );
}
