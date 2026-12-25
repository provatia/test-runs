/**
 * Adding a question set to a test, or to a section of a template: a
 * search, and the sets found, each added by a button of its own once it is
 * read as one.
 */
import type {
  ListedContent,
  QuestionSetVersion,
} from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { usePages } from "../../../api/loading.ts";
import { useOperation } from "../../../api/operation.ts";
import { RefusalNotice, RefusedGroup } from "../../../api/refusal.tsx";
import { Button, Row } from "../../../components/index.ts";
import { ANYTHING, contentPath } from "../../../lists/content-search.tsx";
import { Listing } from "../../../lists/listing.tsx";
import { SearchField } from "../../../lists/search-field.tsx";
import { itemBankStrings } from "../../../locales/item-bank/strings.ts";
import { useStrings } from "../../../locales/localization.tsx";

/** The question sets of the item bank, one of which `onAdd` is given. */
export function SetPicker({
  taken,
  saidOf,
  barOf,
  onAdd,
}: {
  /** The identifiers of the sets the test holds, each of them once. */
  readonly taken: ReadonlySet<string>;
  /** What the row of a set that is not taken says. */
  readonly saidOf?: (set: ListedContent) => string | undefined;
  /** Why `set`, read as `held`, cannot be added, if it cannot. */
  readonly barOf?: (
    set: ListedContent,
    held: QuestionSetVersion,
  ) => string | undefined;
  readonly onAdd: (set: ListedContent, held: QuestionSetVersion) => void;
}): ReactNode {
  const { content } = useStrings();
  const { assembly, questionSet: words } = itemBankStrings.useStrings();
  const [title, setTitle] = useState("");
  const found = usePages<ListedContent>(
    contentPath("section", { ...ANYTHING, title }),
  );
  const reading = useOperation();
  const [bar, setBar] = useState<string>();
  const add = async (set: ListedContent) => {
    setBar(undefined);
    const read = await reading.answerTo<QuestionSetVersion>(
      "GET",
      `/v1/question-sets/${set.id}`,
    );
    if (read?.ok === true) {
      const barred = barOf?.(set, read.value);
      if (barred === undefined) {
        onAdd(set, read.value);
      }
      setBar(barred);
    } else if (read?.problem?.code === "not_a_question_set") {
      // A section that a package brought is listed as a set is, and is none.
      setBar(words.isImported(set.title));
    }
  };
  return (
    <div className="staff-section" role="group" aria-label={words.found}>
      <SearchField label={content.titleContains} onSearch={setTitle} />
      {bar === undefined ? (
        <RefusalNotice refusal={reading.refusal} isOfRows />
      ) : (
        <div className="staff-refusal-of-rows">
          <RefusedGroup>{bar}</RefusedGroup>
        </div>
      )}
      <Listing
        label={words.found}
        pages={found}
        rowKey={({ id }) => id}
        emptyText={title === "" ? words.none : content.noneFound}
      >
        {(set) => (
          <Row
            title={set.title}
            actions={
              taken.has(set.id) ? undefined : (
                <Button
                  label={assembly.addItem(set.title)}
                  onPress={() => {
                    // The operation shows a refusal, and never rejects.
                    void add(set);
                  }}
                >
                  {assembly.add}
                </Button>
              )
            }
          >
            {taken.has(set.id) ? assembly.isTaken : saidOf?.(set)}
          </Row>
        )}
      </Listing>
    </div>
  );
}
