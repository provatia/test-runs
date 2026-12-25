/**
 * The section of a test template that the address of the page of pasted
 * questions may name, for which the questions are chosen once they are saved.
 */
import type { TestTemplate } from "@provatia/platform-client";

import { useLoaded } from "../../../api/loading.ts";
import type { Refusal } from "../../../api/refusal.tsx";
import { useDrafts } from "../../../forms/draft-store.tsx";
import { useStrings } from "../../../locales/localization.tsx";
import { newTestStrings } from "../../../locales/new-test/strings.ts";
import type { Parent } from "../../../navigation/page.tsx";
import { useQuery } from "../../../navigation/routing.tsx";
import {
  type Chosen,
  draftKeyOf,
  EMPTY,
  fill,
  type Filled,
  idsIn,
  sectionsOf,
} from "./filled.ts";

/** What the address says that new questions are for. */
interface NamedSection {
  /** The title of the section, once it is read, if the address names one. */
  readonly section: string | undefined;
  /** Whether it names one that is not read, and why where that is known. */
  readonly isUnread: boolean;
  readonly refusal: Refusal | undefined;
  /** The page of the section, or that of the questions where it names none. */
  readonly parent: Parent;
  /** Chooses `questions` for the section, after what is chosen there. */
  readonly choose: (questions: readonly Chosen[]) => void;
}

/** The section that the address names. */
export function useNamedSection(): NamedSection {
  const strings = useStrings();
  const { section: words } = newTestStrings.useStrings();
  const drafts = useDrafts();
  const query = useQuery();
  const id = query.get("template") ?? undefined;
  const named = query.get("section") ?? "";
  const { value: template, refusal } = useLoaded<TestTemplate>(
    id && `/v1/test-templates/${encodeURIComponent(id)}`,
  );
  const section =
    template &&
    sectionsOf(template).find(({ qti_identifier: each }) => each === named);
  return {
    section: section?.title,
    isUnread: id !== undefined && template === undefined,
    refusal,
    parent:
      id === undefined || section === undefined
        ? { to: "/item-bank", title: strings.areas.itemBank }
        : {
            to: `/item-bank/templates/${id}/sections/${named}`,
            title: words.title(section.title),
          },
    choose: (questions) => {
      if (id === undefined || section === undefined) {
        return;
      }
      const key = draftKeyOf(id);
      const filled = (drafts.read(key) as Filled | undefined) ?? EMPTY;
      const taken = new Set(idsIn(filled));
      drafts.keep(
        key,
        fill(filled, section, (chosen) => [
          ...chosen,
          ...questions.filter((question) => !taken.has(question.id)),
        ]),
      );
    },
  };
}
