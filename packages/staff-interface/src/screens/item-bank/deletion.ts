/**
 * The deletion of a content object. A preview keeps nothing: the assessment
 * platform ends one that holds a deletion up, which is then asked for again
 * until the preview is gone.
 */
import type { Content, ReferencedBy } from "@provatia/platform-client";
import { useEffect, useRef, useState } from "react";

import { type Read, useOperation } from "../../api/operation.ts";
import type { Refusal } from "../../api/refusal.tsx";
import { itemBankStrings } from "../../locales/part-strings.ts";
import { useNavigate } from "../../navigation/routing.tsx";
import { useToast } from "../../toast.tsx";

/**
 * How often a deletion that a preview holds up is asked for, a second apart.
 * A preview was gone after 3 to 6 seconds.
 */
const MAX_ASKED = 15;

/** Whether `referencedBy` states nothing, as while a preview is ending. */
function isEmpty(referencedBy: ReferencedBy): boolean {
  return Object.values(referencedBy).every(
    (users) => users === 0 || (Array.isArray(users) && users.length === 0),
  );
}

/** The deletion of a content object, as its page shows it. */
interface Deletion {
  /** Deletes the content, and opens the list it was in. */
  readonly remove: () => Promise<void>;
  /** Why it was not deleted, but for a preview. */
  readonly refusal: Refusal | undefined;
  /**
   * The preview that holds it up, if one does: `ending` while the deletion is
   * asked for again, and `left` once that took too long.
   */
  readonly preview: "ending" | "left" | undefined;
}

/**
 * The deletion of the content `id`, called `title`, with the versions it has
 * as it was read as `read`.
 */
export function useDeletion({ id, title }: Content, read: Read): Deletion {
  const { itemBank: words } = itemBankStrings.useStrings();
  const { answerTo, refusal } = useOperation();
  const [preview, setPreview] = useState<Deletion["preview"]>();
  const say = useToast();
  const navigate = useNavigate();
  const isShown = useRef(false);
  useEffect(() => {
    isShown.current = true;
    return () => {
      isShown.current = false;
    };
  }, []);
  const remove = async () => {
    if (preview === "ending") {
      return;
    }
    for (let asked = 1; ; asked += 1) {
      const answer = await answerTo<undefined>("DELETE", `/v1/content/${id}`, {
        changes: { tag: read.tag, renew: () => Promise.resolve() },
      });
      if (answer?.ok === true) {
        say(words.isDeleted(title));
        // Whoever went elsewhere meanwhile stays there.
        if (isShown.current) {
          navigate("/item-bank");
        }
        return;
      }
      if (answer?.status === 412) {
        await read.renew();
      }
      const referencedBy = answer?.problem?.referenced_by;
      if (referencedBy === undefined || !isEmpty(referencedBy)) {
        setPreview(undefined);
        return;
      }
      if (asked === MAX_ASKED) {
        setPreview("left");
        return;
      }
      setPreview("ending");
      await new Promise((resolve) => setTimeout(resolve, 1000));
    }
  };
  return {
    remove,
    refusal: preview === undefined ? refusal : undefined,
    preview,
  };
}
