/**
 * A question with its right answer, and a passage, as the player's item
 * renderer shows them on their pages.
 */
import type { StoredPassage, StoredQuestion } from "@provatia/platform-client";
import { type ReactNode, useEffect, useMemo, useState } from "react";

import { useFile } from "../../../api/file.ts";
import { ReadInPlace } from "../../../api/reads.tsx";
import { type Answered, ItemShown } from "../../../item/item-shown.tsx";
import { itemBankStrings } from "../../../locales/part-strings.ts";
import { fileAddress } from "./files.tsx";
import { XHTML } from "./words.ts";

/** The namespace of the documents of QTI 3. */
const QTI = "http://www.imsglobal.org/xsd/imsqtiasi_v3p0";

/** The response of a text that asks one. */
export const RESPONSE = "RESPONSE";

/** Where a document lies. */
type Place = Pick<StoredQuestion, "root" | "path">;

/** Has every file that `document` of `place` names read from the API. */
function withFiles(document: Document, { root, path }: Place): string {
  for (const name of ["src", "data"]) {
    for (const element of document.querySelectorAll(`[${name}]`)) {
      const address = fileAddress(root, path, element.getAttribute(name) ?? "");
      if (address !== undefined) {
        element.setAttribute(name, address);
      }
    }
  }
  return new XMLSerializer().serializeToString(document);
}

/** `text` of an XML document as a value of the base type `type`. */
function valueOf(type: string, text: string): unknown {
  switch (type) {
    case "integer":
    case "float":
      return Number(text);
    case "boolean":
      return text === "true";
    case "pair":
    case "directedPair":
      return text.split(/\s+/);
    case "point":
      return text.split(/\s+/).map(Number);
    default:
      return text;
  }
}

/** The right answers that the item `document` declares, by its responses. */
function rightAnswers(document: Document): Answered["responses"] {
  const answers: Record<string, unknown> = {};
  for (const declared of document.getElementsByTagNameNS(
    QTI,
    "qti-response-declaration",
  )) {
    const type = declared.getAttribute("base-type") ?? "identifier";
    const values = Array.from(
      declared.querySelectorAll(":scope > qti-correct-response > qti-value"),
      ({ textContent }) => valueOf(type, textContent.trim()),
    );
    if (values.length > 0) {
      answers[declared.getAttribute("identifier") ?? ""] =
        declared.getAttribute("cardinality") === "single"
          ? { base: { [type]: values[0] } }
          : { list: { [type]: values } };
    }
  }
  return answers;
}

/**
 * Leaves what `document` asks in the place of each essay, whose right answer
 * no document declares: its field would say that there is no answer.
 */
function withoutEssays(document: Document): void {
  for (const essay of document.querySelectorAll(
    "qti-extended-text-interaction",
  )) {
    const asked = document.createElementNS(XHTML, "div");
    asked.append(...(essay.querySelector("qti-prompt")?.childNodes ?? []));
    essay.replaceWith(asked);
  }
}

/** The text `markup` of a document at `place`, as candidates read it. */
export function TextShown({
  markup,
  language,
  place,
  right = [],
}: {
  readonly markup: string;
  readonly language: string | undefined;
  readonly place: Place;
  /**
   * The right ones of the options it asks to choose from, or of the pairs of
   * its statements with a column, if any is known.
   */
  readonly right?: readonly string[];
}): ReactNode {
  const { root, path } = place;
  // Each render of a pasted question brings a list of its own.
  const chosen = right.join();
  const answered = useMemo<Answered>(() => {
    const type = chosen.includes(" ") ? "directedPair" : "identifier";
    const areSeveral = type === "directedPair" || chosen.includes(",");
    // Without it the renderer takes one alone.
    const declared = areSeveral
      ? `<qti-response-declaration identifier="${RESPONSE}" cardinality="multiple" base-type="${type}"/>`
      : "";
    const document = new DOMParser().parseFromString(
      `<qti-assessment-item xmlns="${QTI}" identifier="text" title="" adaptive="false" time-dependent="false">${declared}<qti-item-body><div xmlns="${XHTML}">${markup}</div></qti-item-body></qti-assessment-item>`,
      "application/xml",
    );
    if (language !== undefined) {
      document.documentElement.setAttribute("xml:lang", language);
    }
    return {
      kernel_url: window.location.origin,
      markup: withFiles(document, { root, path }),
      stimuli: [],
      responses:
        chosen === ""
          ? {}
          : {
              [RESPONSE]: areSeveral
                ? {
                    list: {
                      [type]: chosen
                        .split(",")
                        .map((each) => valueOf(type, each)),
                    },
                  }
                : { base: { identifier: chosen } },
            },
    };
  }, [markup, language, root, path, chosen]);
  return <ItemShown answered={answered} />;
}

/** Says of `sounds` for whoever assigns access needs if one tests listening. */
function Listening({
  sounds = [],
}: {
  readonly sounds: StoredPassage["passage"]["sounds"];
}): ReactNode {
  const { contentPage: words } = itemBankStrings.useStrings();
  return sounds.some(({ tests_listening: isTested }) => isTested === true) ? (
    <p>{words.testsListening}</p>
  ) : null;
}

/** The question `stored`, with its right answer marked. */
export function QuestionShown({
  stored,
}: {
  readonly stored: StoredQuestion;
}): ReactNode {
  const { contentPage: words } = itemBankStrings.useStrings();
  const { id, version, root, path, question } = stored;
  const { file, refusal, retry } = useFile(
    `/v1/content/${id}/versions/${String(version)}`,
  );
  const [answered, setAnswered] = useState<Answered>();
  useEffect(() => {
    // The text of a file read whole never fails.
    void file?.text().then((text) => {
      const document = new DOMParser().parseFromString(text, "application/xml");
      withoutEssays(document);
      setAnswered({
        kernel_url: window.location.origin,
        responses: rightAnswers(document),
        markup: withFiles(document, { root, path }),
        stimuli: [],
      });
    });
  }, [file, root, path]);
  const { explanation, language, sounds } = question;
  return answered === undefined ? (
    <ReadInPlace
      isAwaited={refusal === undefined}
      refusal={refusal}
      onRetry={retry}
    />
  ) : (
    <div className="staff-shown">
      <ItemShown answered={answered} isSolution />
      <Listening sounds={sounds} />
      {explanation === undefined ? null : (
        <section className="staff-section">
          <h2>{words.explanation}</h2>
          <TextShown markup={explanation} language={language} place={stored} />
        </section>
      )}
    </div>
  );
}

/** The text of the passage `stored`. */
export function PassageShown({
  stored,
}: {
  readonly stored: StoredPassage;
}): ReactNode {
  const { text, language, sounds } = stored.passage;
  return (
    <div className="staff-shown">
      <TextShown markup={text} language={language} place={stored} />
      <Listening sounds={sounds} />
    </div>
  );
}
