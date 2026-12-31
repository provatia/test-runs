/**
 * An item as the candidate was asked it, with the answer they gave, as the
 * player's item renderer shows it, read-only.
 */
// Defines the item renderer the screen shows.
import {
  defaultRegistry,
  Registry,
  RetrieveFileEvent,
} from "@provatia/player-components";
import { wordsIn } from "@provatia/player-components/word-count";
import { NOTICE } from "@provatia/tokens/parts/notice";
import { type ReactNode, useLayoutEffect, useRef } from "react";

import { requestFile } from "../api/api.ts";
import { useElementLocale } from "../language/element-locale.ts";
import type { Strings } from "../locales/locale.ts";
import { useStrings } from "../locales/localization.tsx";

/** An item with an answer, as the API gives it. */
export interface Answered {
  readonly kernel_url: string;
  readonly markup: string;
  readonly stimuli: readonly {
    readonly identifier: string;
    readonly markup: string;
  }[];
  readonly responses: Readonly<Record<string, unknown>>;
}

/** A file of a response; a marker is given the extension of its name alone. */
export interface AnswerFile {
  readonly id: string;
  readonly mime: string;
  readonly name?: string;
  readonly extension?: string;
}

/** What may hold files in the JSON binding of a QTI value. */
interface FileHolder {
  readonly base?: { readonly file?: AnswerFile } | null;
  readonly list?: { readonly file?: readonly AnswerFile[] };
  readonly record?: readonly FileHolder[];
}

/** The files that `responses` hold, those of the fields of a record too. */
export function filesOf(
  responses: Answered["responses"],
): readonly AnswerFile[] {
  const filesIn = ({
    base,
    list,
    record,
  }: FileHolder): readonly AnswerFile[] => [
    ...(base?.file === undefined ? [] : [base.file]),
    ...(list?.file ?? []),
    ...(record ?? []).flatMap(filesIn),
  ];
  return Object.values(responses).flatMap((value) =>
    filesIn(value as FileHolder),
  );
}

/**
 * The item renderer's registry with what a marker alone reads, in the words of
 * `strings` and of `language`: a rubric block that the candidate did not read
 * stands apart under its name, since beside an answer it would read as part of
 * it, and beneath an essay of `responses` stands how many words it has, where
 * some number is asked for.
 */
function registryOf(
  responses: Answered["responses"],
  strings: Strings,
  language: string,
): Registry {
  const shownOf = defaultRegistry.get("qti-rubric-block");
  const registry = new Registry(defaultRegistry);
  registry.define("qti-rubric-block", (element, context) => {
    const shown = shownOf?.(element, context);
    if (
      shown === undefined ||
      element.getAttribute("view")?.split(/\s+/).includes("candidate") === true
    ) {
      return shown;
    }
    const guide = document.createElement("div");
    // It stands in the shadow root of the item's body, where no stylesheet of
    // the page applies, so it wears the part of a notice in one of its own.
    const root = guide.attachShadow({ mode: "open" });
    root.adoptedStyleSheets = [NOTICE];
    const surface = document.createElement("section");
    surface.className = "provatia-notice";
    surface.setAttribute("aria-labelledby", "name");
    const heading = document.createElement("strong");
    heading.id = "name";
    heading.lang = language;
    heading.textContent = strings.guideForMarkers;
    const text = document.createElement("div");
    text.append(heading, document.createElement("slot"));
    surface.append(text);
    root.append(surface);
    guide.append(shown);
    return guide;
  });
  const essayOf = defaultRegistry.get("qti-extended-text-interaction");
  registry.define("qti-extended-text-interaction", (element, context) => {
    const shown = essayOf?.(element, context);
    const least = element.getAttribute("data-least-words") ?? undefined;
    const greatest = element.getAttribute("data-greatest-words") ?? undefined;
    const { base } = (responses[
      element.getAttribute("response-identifier") ?? ""
    ] ?? {}) as { readonly base?: { readonly string?: string } | null };
    if (
      shown === undefined ||
      base?.string === undefined ||
      (least ?? greatest) === undefined
    ) {
      return shown;
    }
    const count = document.createElement("p");
    count.lang = language;
    count.textContent = strings.wordsAsked(
      wordsIn(base.string),
      least,
      greatest,
    );
    const counted = document.createDocumentFragment();
    counted.append(shown, count);
    return counted;
  });
  return registry;
}

/** The file that `GET path` answers with; rejects where it is refused. */
async function fileAt(path: string, signal: AbortSignal): Promise<Blob> {
  const answer = await requestFile("GET", path, { signal });
  if (!answer.ok) {
    throw new Error(`the platform answered ${path} with ${answer.status}`);
  }
  return answer.value;
}

/** The item `answered`. */
export function ItemShown({
  answered,
  files,
  isSolution = false,
}: {
  readonly answered: Answered;
  /**
   * The path of the API under which the files of a candidate's answer stand,
   * each by its identifier: a drawing is shown from its file.
   */
  readonly files?: string;
  /** Whether its answer is the right one, to be marked as such. */
  readonly isSolution?: boolean;
}): ReactNode {
  const host = useRef<HTMLDivElement>(null);
  const locale = useElementLocale();
  const strings = useStrings();
  // The page is drawn no sooner than the item is in it.
  useLayoutEffect(() => {
    const leaving = new AbortController();
    const item = document.createElement("provatia-item");
    if (files !== undefined) {
      item.addEventListener(RetrieveFileEvent.type, (event) => {
        event.bytes = fileAt(`${files}/${event.file}`, leaving.signal);
      });
    }
    item.registry = registryOf(answered.responses, strings, locale.language);
    item.base = answered.kernel_url;
    item.locale = locale;
    item.markup = answered.markup;
    item.stimuli = answered.stimuli;
    item.responses = answered.responses as typeof item.responses;
    item.readOnly = true;
    if (isSolution) {
      item.status = "solution";
    }
    host.current?.replaceChildren(item);
    return () => {
      item.remove();
      leaving.abort();
    };
  }, [answered, files, locale, strings, isSolution]);
  return <div ref={host} className="staff-response" />;
}
