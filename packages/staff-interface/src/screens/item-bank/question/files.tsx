/**
 * The files of a question or a passage: where the texts of a document find
 * them, and the storing of another beside them.
 */
import type { QuestionFile } from "@provatia/platform-client";
import { createContext, type ReactNode, use, useMemo, useRef } from "react";
import { flushSync } from "react-dom";

import { type Operation, useOperation } from "../../../api/operation.ts";
import { useStableCallback } from "../../../stable-callback.ts";
import { passedOn } from "../passed-on.ts";

/** The files of the document whose texts stand beneath. */
interface Files {
  /** The address of the file that a text names `source`, once it has one. */
  readonly addressOf: (source: string) => string | undefined;
  /**
   * Has `store` store a file beside the others, one at a time, in the root it
   * is given, and `take` the name by which a text calls the file.
   */
  readonly add: (
    store: (root: string | undefined) => Promise<QuestionFile | undefined>,
    take: (name: string) => void,
  ) => Promise<void>;
}

/** The base that a path of a root is resolved against, which no address has. */
const ROOT = "root:///";

/** The address of the file that a document at `path` of `root` calls `source`. */
export function fileAddress(
  root: string,
  path: string,
  source: string,
): string | undefined {
  const { protocol, pathname } = new URL(source, `${ROOT}${path}`);
  return protocol === "root:"
    ? `/v1/question-files/${root}${pathname}`
    : undefined;
}

/**
 * What a document at the head of a root calls the file that one at `path`
 * calls `source`.
 */
export function nameAtHead(path: string, source: string): string {
  const { protocol, pathname } = new URL(source, `${ROOT}${path}`);
  return protocol === "root:" ? pathname.slice(1) : source;
}

/** What a document at `path` calls the file at `file` of its root. */
function nameFrom(path: string, file: string): string {
  return "../".repeat(path.split("/").length - 1) + file;
}

/** The files of the texts beneath, which {@link FilesOf} gives a document. */
export const FilesContext = createContext<Files>({
  addressOf: () => undefined,
  add: () => Promise.resolve(),
});

/** The address of the file that a text beneath a {@link FilesOf} names. */
export function useAddressOf(): Files["addressOf"] {
  return use(FilesContext).addressOf;
}

/** What a field that takes files does with one. */
interface Storing extends Pick<Operation, "isPending" | "refusal"> {
  /**
   * Stores `file` beside the others, and gives `take`, a callback of the last
   * render, the name by which a text calls it, unless it is refused, which
   * `refusal` then holds. Never rejects.
   */
  readonly store: (file: File, take: (name: string) => void) => Promise<void>;
}

/** The storing of the files of a field beneath a {@link FilesOf}. */
export function useStoring(): Storing {
  const { add } = use(FilesContext);
  const { send, isPending, refusal } = useOperation();
  return {
    isPending,
    refusal,
    store: (content, take) =>
      add(
        async (root) =>
          (
            await send<QuestionFile>(
              "POST",
              `/v1/question-files${root === undefined ? "" : `?root=${root}`}`,
              passedOn({ content, mediaType: "application/octet-stream" }),
            )
          )?.value,
        take,
      ),
  };
}

/**
 * Gives the texts of `children` the files of the document at `path` of
 * `root`, which the first file stored makes where there is none yet.
 */
export function FilesOf({
  root,
  path,
  onRoot,
  onStoring,
  children,
}: {
  readonly root: string | undefined;
  readonly path: string;
  readonly onRoot: (root: string) => void;
  /**
   * Tells whether a file is on its way, which no text names yet: what is saved
   * by then lacks it.
   */
  readonly onStoring: (isStoring: boolean) => void;
  readonly children: ReactNode;
}): ReactNode {
  const made = useStableCallback(onRoot);
  /** The root the last file was stored in, which the next one waits for. */
  const last = useRef(Promise.resolve(root));
  /** How many files are on their way. */
  const underway = useRef(0);
  const told = useStableCallback(onStoring);
  const files = useMemo<Files>(
    () => ({
      addressOf: (source) =>
        root === undefined ? undefined : fileAddress(root, path, source),
      add: async (store, take) => {
        const storing = last.current.then(store);
        last.current = Promise.all([last.current, storing]).then(
          ([before, stored]) => stored?.root ?? before,
        );
        underway.current += 1;
        told(true);
        const stored = await storing;
        if (stored !== undefined) {
          // React draws what an answer changes later than what typing does,
          // and what is typed until then would take the file back.
          flushSync(() => {
            made(stored.root);
            take(nameFrom(path, stored.path));
          });
        }
        underway.current -= 1;
        told(underway.current > 0);
      },
    }),
    [root, path, made, told],
  );
  return <FilesContext value={files}>{children}</FilesContext>;
}
