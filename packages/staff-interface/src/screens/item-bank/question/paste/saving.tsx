/**
 * The saving of the questions of a pasted text: each on its own, under a key
 * that its words give it, so that saving again after an interruption repeats
 * none.
 */
import type { Question, StoredQuestion } from "@provatia/platform-client";
import { type ReactNode, useEffect, useRef, useState } from "react";

import { useOperation } from "../../../../api/operation.ts";
import { RefusalNotice } from "../../../../api/refusal.tsx";
import { Button, Notice } from "../../../../components/index.ts";
import { useDrafts } from "../../../../forms/draft-store.tsx";
import { questionStrings } from "../../../../locales/part-strings.ts";
import { fileUnder } from "../../topic.tsx";
import { pointsOf } from "../answers/asked.ts";
import { rememberLanguage } from "../language-field.tsx";
import { costOf, type Entered, type Found } from "./found.tsx";
import { keepLoss } from "./losses.tsx";
import { numbersOfPictures, questionOf } from "./plain-question.ts";

/** What is entered on the page. */
export interface Pasted extends Entered {
  /** Tells the questions of this text from the same ones pasted another day. */
  readonly batch: string;
  readonly text: string;
}

/** The idempotency key of `question` in the text `batch`. */
async function keyOf(batch: string, question: Question): Promise<string> {
  const digest = await crypto.subtle.digest(
    "SHA-256",
    new TextEncoder().encode(batch + JSON.stringify(question)),
  );
  return Array.from(new Uint8Array(digest), (byte) =>
    byte.toString(16).padStart(2, "0"),
  ).join("");
}

/**
 * The button that saves those of the questions `found` that are not saved yet,
 * and how many are. It counts them alone, and the page takes them once all are
 * saved or one was refused: were everything shown of a text drawn again for
 * each of its questions, one would take the longer to save the more there are.
 */
export function Saving({
  draftKey,
  pasted,
  found,
  passage,
  isReady,
  onBegin,
  onEnd,
}: {
  /** The key of the draft `pasted`, which has each question as it is saved. */
  readonly draftKey: string;
  readonly pasted: Pasted;
  readonly found: readonly Found[];
  /** The passage that every question is about, if they are about one. */
  readonly passage: string | undefined;
  /** Whether the text is read, and every picture of it stored. */
  readonly isReady: boolean;
  /** Says whether they can be saved, and has nothing entered meanwhile. */
  readonly onBegin: () => boolean;
  /** Takes the questions saved, those from before among them. */
  readonly onEnd: (saved: Entered["saved"]) => void;
}): ReactNode {
  const editor = questionStrings.useStrings();
  const { paste: words } = editor;
  const drafts = useDrafts();
  const operation = useOperation();
  /** How many are saved while others are on their way. */
  const [count, setCount] = useState<number>();
  const isLeft = useRef(false);
  useEffect(() => {
    isLeft.current = false;
    return () => {
      isLeft.current = true;
    };
  }, []);
  const others = found.filter(({ item }) => item === undefined);
  const before = found.length - others.length;
  const { batch, root, pictures, language, wrongCosts } = pasted;
  const topic = pasted.topic.trim();

  /**
   * The item and the version that `each` is stored as, unless that is refused:
   * those it has, where nothing but its topic has changed.
   */
  const store = async (
    each: Found,
  ): Promise<Pick<StoredQuestion, "id" | "version"> | undefined> => {
    const { [each.words]: earlier } = pasted.saved;
    const cost = costOf(each, wrongCosts);
    const question = {
      ...questionOf(each.question, pictures, language),
      ...(each.points !== undefined && { points: pointsOf(each.points) }),
      ...(cost !== undefined && { wrong_costs: pointsOf(cost) }),
      // One about a passage lies where the passage does.
      ...(earlier !== undefined
        ? { version: earlier.version }
        : passage !== undefined
          ? { passage }
          : numbersOfPictures(each.question).length > 0 && { root }),
    };
    const stored =
      earlier?.content === each.content
        ? { id: earlier.item, version: earlier.version }
        : (
            await operation.send<StoredQuestion>(
              "POST",
              earlier === undefined
                ? "/v1/questions"
                : `/v1/questions/${earlier.item}/versions`,
              { body: question, key: await keyOf(batch, question) },
            )
          )?.value;
    return stored !== undefined &&
      (topic === (earlier?.topic ?? "") ||
        (await fileUnder(operation, stored.id, topic)))
      ? stored
      : undefined;
  };
  const save = async () => {
    let { saved } = pasted;
    for (const [index, each] of others.entries()) {
      setCount(before + index);
      const stored = await store(each);
      if (isLeft.current) {
        // A page that was left keeps no more of what is saved, and so saves no
        // more: the question just sent is sent again under its key.
        return;
      }
      if (stored === undefined) {
        // The operation shows why, and what is saved stays saved.
        break;
      }
      const { id: item, version } = stored;
      const { words: named, name: text, content, block } = each;
      saved = { ...saved, [named]: { item, version, content, topic } };
      // In the browser at once, which may be killed before the last.
      drafts.keep(draftKey, { ...pasted, saved });
      rememberLanguage(language);
      if (block.leftOut.length > 0) {
        keepLoss(drafts, { item, language, text, leftOut: block.leftOut });
      }
    }
    setCount(undefined);
    onEnd(saved);
  };

  const isSaving = count !== undefined;
  const kept = count ?? before;
  const said = kept === 0 ? null : words.keptOf(kept, found.length);
  return (
    <>
      <RefusalNotice refusal={operation.refusal} />
      {isSaving ? <Notice>{editor.saving}</Notice> : null}
      <div className="staff-actions">
        <Button
          variant="primary"
          isDisabled={!isReady}
          onPress={async () => {
            if (!isSaving && onBegin()) {
              await save();
            }
          }}
        >
          {before === 0
            ? words.save(found.length)
            : words.saveOthers(others.length)}
        </Button>
        {isSaving ? <p>{said}</p> : null}
        {/* Read out as it enters, once the saving stops, not at each question. */}
        <p role="status">{isSaving ? null : said}</p>
      </div>
    </>
  );
}
