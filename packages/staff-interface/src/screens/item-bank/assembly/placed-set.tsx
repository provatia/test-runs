/**
 * A question set in the place of a section of a test: what it gives, the
 * version taken, and, where the test has no other section, its removal. Its
 * title, its instructions, and its items are its own.
 */
import type {
  ListedContent,
  QuestionSetVersion,
} from "@provatia/platform-client";
import type { ReactNode } from "react";

import { useLoaded } from "../../../api/loading.ts";
import { RefusalNotice } from "../../../api/refusal.tsx";
import { Button } from "../../../components/index.ts";
import { itemBankStrings } from "../../../locales/item-bank/strings.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import { Link } from "../../../navigation/routing.tsx";
import type { PlacedSet } from "./draft.ts";
import { WITHOUT_MAXIMUM } from "./refused.ts";
import { saidGiven } from "./said.ts";
import { VersionSelect } from "./version.tsx";

/** The question set `set`, titled `title`. */
export function PlacedSetRow({
  set,
  title,
  content,
  members,
  onChange,
  onRemove,
}: {
  readonly set: PlacedSet;
  readonly title: string;
  /** The set as the item bank lists it, once it is read. */
  readonly content: ListedContent | undefined;
  /** The members of it that the last refusal names. */
  readonly members: readonly string[];
  readonly onChange: (set: PlacedSet) => void;
  /** Removes it, where the line of its section does not. */
  readonly onRemove: (() => void) | undefined;
}): ReactNode {
  const {
    assembly: words,
    itemBank,
    questionSet,
  } = itemBankStrings.useStrings();
  const language = useLanguage();
  const stored = useLoaded<QuestionSetVersion>(
    `/v1/question-sets/${set.id}${set.version === undefined ? "" : `?version=${String(set.version)}`}`,
  );
  const holds = stored.value?.question_set;
  return (
    <>
      <div className="provatia-row-body">
        <div className="provatia-row-text">
          <p>
            <Link to={`/item-bank/${set.id}`}>{title}</Link>
          </p>
          <div className="provatia-row-note">
            {[
              itemBank.kinds.section,
              ...(holds === undefined
                ? []
                : [
                    words.itemsHeld(holds.items.length, undefined),
                    saidGiven(
                      holds.select?.toString() ?? "",
                      holds.items.length,
                      holds.shuffle,
                      words,
                      language,
                    ),
                  ]),
            ].join(" \u00b7 ")}
          </div>
        </div>
        <div className="provatia-row-actions">
          <VersionSelect
            name={title}
            latest={content?.version}
            version={set.version}
            errorMessage={
              members.includes(WITHOUT_MAXIMUM)
                ? questionSet.rules.withoutMaximum
                : ["", "question_set", "version"].some((each) =>
                      members.includes(each),
                    )
                  ? questionSet.rules.placed
                  : undefined
            }
            onChange={(version) => {
              onChange({ ...set, version });
            }}
          />
          {onRemove === undefined ? null : (
            <Button
              label={words.removeItem(title)}
              variant="text"
              onPress={onRemove}
            >
              {words.remove}
            </Button>
          )}
        </div>
      </div>
      <RefusalNotice refusal={stored.refusal} />
    </>
  );
}
