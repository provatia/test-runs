/**
 * An item as the candidate was asked it, with the answer they gave, as the
 * player's item renderer shows it, read-only.
 */
// Defines the item renderer the screen shows.
import { defaultRegistry, Registry } from "@provatia/player-components";
import { NOTICE } from "@provatia/tokens/parts/notice";
import { type ReactNode, useEffect, useRef } from "react";

import { useElementLocale } from "../language/element-locale.ts";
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

/** A file of a response; a marker is given none's name. */
export interface AnswerFile {
  readonly id: string;
  readonly mime: string;
  readonly name?: string;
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
 * The item renderer's registry, but that a rubric block the candidate did not
 * read stands apart as `name`: beside an answer it would read as part of it.
 */
function namingGuides(name: string): Registry {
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
    const guide = document.createElement("section");
    guide.ariaLabel = name;
    // It stands in the shadow root of the item's body, where no stylesheet of
    // the page applies, so it wears the part of a notice in one of its own.
    const root = guide.attachShadow({ mode: "open" });
    root.adoptedStyleSheets = [NOTICE];
    const surface = document.createElement("div");
    surface.className = "provatia-notice";
    const heading = document.createElement("strong");
    heading.textContent = name;
    const text = document.createElement("div");
    text.append(heading, document.createElement("slot"));
    surface.append(text);
    root.append(surface);
    guide.append(shown);
    return guide;
  });
  return registry;
}

/** The item `answered`. */
export function ItemShown({
  answered,
  isSolution = false,
}: {
  readonly answered: Answered;
  /** Whether its answer is the right one, to be marked as such. */
  readonly isSolution?: boolean;
}): ReactNode {
  const host = useRef<HTMLDivElement>(null);
  const locale = useElementLocale();
  const { markingGuide: guide } = useStrings();
  useEffect(() => {
    const item = document.createElement("provatia-item");
    item.registry = namingGuides(guide);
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
    };
  }, [answered, locale, guide, isSolution]);
  return <div ref={host} className="staff-response" />;
}
