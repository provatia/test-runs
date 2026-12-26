/**
 * A reference simulation of `programmes/`, read for an author who writes it
 * again on the screens: its test, its questions, and one of its scripts,
 * which states the scores its package gives for some answers.
 */
import { readdirSync, readFileSync } from "node:fs";

import type { Page } from "@playwright/test";

import { writeSimulation } from "../steps/written-simulations.ts";

/** A question of a reference simulation. */
export interface ReferenceQuestion {
  readonly kind: "one_answer" | "statements" | "typed";
  readonly text: string;
  /** What is chosen from or judged, by its identifier. */
  readonly entries: Readonly<Record<string, string>>;
  /** What statements are judged as, by its identifier. */
  readonly columns: Readonly<Record<string, string>>;
  /** Its right answer, or none for one that is only practised. */
  readonly right: readonly string[];
}

/** What a test part and a section state. */
export interface ReferenceUnit {
  readonly identifier: string;
  readonly title: string;
  /** Its time limit in seconds, or 0 for none of its own. */
  readonly seconds: number;
}

/** A section with its questions by their identifiers, in order. */
export interface ReferenceSection extends ReferenceUnit {
  readonly questions: readonly string[];
}

/** A test part with its sections. */
export interface ReferencePart extends ReferenceUnit {
  readonly sections: readonly ReferenceSection[];
}

/** A test with its questions. */
export interface ReferenceTest {
  readonly parts: readonly ReferencePart[];
  readonly questions: Readonly<Record<string, ReferenceQuestion>>;
}

/** Answers, and the scores they give. */
export interface Script {
  /** The values answered, by the question's identifier. */
  readonly answers: ReadonlyMap<string, readonly string[]>;
  readonly scores: Readonly<Record<string, number>>;
}

/** The value of a response in a script. */
type Value =
  | { readonly base: Readonly<Record<string, string | number>> }
  | { readonly list: Readonly<Record<string, readonly (readonly string[])[]>> };

/** Reads the package of `programme` with the parser of the browser of `page`. */
export function readReferenceTest(
  page: Page,
  programme: string,
): Promise<ReferenceTest> {
  const directory = new URL("package/", writeSimulation(programme));
  const read = (path: string) => readFileSync(new URL(path, directory), "utf8");
  const items = readdirSync(new URL("items/", directory)).map(
    (file) => [file.replace(/\.xml$/, ""), read(`items/${file}`)] as const,
  );
  return page.evaluate(
    ({ test, items }) => {
      const parse = (text: string) =>
        new DOMParser().parseFromString(text, "application/xml");
      const all = (within: ParentNode, selector: string) =>
        Array.from(within.querySelectorAll(selector));
      const says = (element: Element | null | undefined) =>
        element?.textContent.trim() ?? "";
      const states = (element: Element, name: string) =>
        element.getAttribute(name) ?? "";
      const textsOf = (elements: readonly Element[]) =>
        Object.fromEntries(
          elements.map((each) => [states(each, "identifier"), says(each)]),
        );
      const unit = (element: Element) => ({
        identifier: states(element, "identifier"),
        title: states(element, "title"),
        seconds: Number(
          element
            .querySelector(":scope > qti-time-limits")
            ?.getAttribute("max-time") ?? 0,
        ),
      });
      const question = (text: string) => {
        const item = parse(text);
        const [statements, columns] = all(item, "qti-simple-match-set");
        const choices = all(item, "qti-simple-choice");
        const isTyped = item.querySelector("qti-text-entry-interaction");
        return {
          kind:
            statements !== undefined
              ? ("statements" as const)
              : isTyped === null
                ? ("one_answer" as const)
                : ("typed" as const),
          text: says(item.querySelector("qti-prompt, qti-item-body > p")),
          entries: textsOf(
            statements === undefined
              ? choices
              : Array.from(statements.children),
          ),
          columns: textsOf(Array.from(columns?.children ?? [])),
          right: all(item, "qti-correct-response > qti-value").map(says),
        };
      };
      const held = parse(test);
      return {
        parts: all(held, "qti-test-part").map((part) => ({
          ...unit(part),
          sections: all(part, "qti-assessment-section").map((section) => ({
            ...unit(section),
            questions: all(section, "qti-assessment-item-ref").map((each) =>
              states(each, "identifier"),
            ),
          })),
        })),
        questions: Object.fromEntries(
          items.map(([identifier, text]) => [identifier, question(text)]),
        ),
      };
    },
    { test: read("test.xml"), items },
  );
}

/**
 * The answers and scores of the script `name` of `programme`, whose
 * questions are those of `test`. Each answer goes to the question the
 * script names last, or that a test part begins with.
 */
export function readScript(
  programme: string,
  name: string,
  { parts }: ReferenceTest,
): Script {
  const { steps } = JSON.parse(
    readFileSync(
      new URL(`../../../programmes/${programme}/runs/${name}`, import.meta.url),
      "utf8",
    ),
  ) as {
    readonly steps: readonly {
      readonly input?: {
        readonly type: string;
        readonly target?: { readonly item: string };
        readonly responses?: { readonly RESPONSE: Value };
      };
      /** In place of an input, a letter or a dot for each question of a section. */
      readonly answers?: Readonly<Record<string, string>>;
      readonly expect?: {
        readonly test: {
          readonly variables?: Readonly<
            Record<string, { readonly base: { readonly float: number } }>
          >;
        };
      };
    }[];
  };
  const answers = new Map<string, readonly string[]>();
  let part = 0;
  let question = parts[0]?.sections[0]?.questions[0] ?? "";
  for (const { input, answers: letters } of steps) {
    for (const { identifier, questions } of parts[part]?.sections ?? []) {
      for (const [place, each] of questions.entries()) {
        const letter = letters?.[identifier]?.[place] ?? ".";
        if (letter !== ".") {
          question = each;
          answers.set(question, [letter]);
        }
      }
    }
    if (input?.type === "endTestPart") {
      part += 1;
      question = parts[part]?.sections[0]?.questions[0] ?? "";
    }
    question = input?.target?.item ?? question;
    const response = input?.responses?.RESPONSE;
    if (response !== undefined) {
      const values =
        "base" in response
          ? Object.values(response.base).map(String)
          : Object.values(response.list).flatMap((pairs) =>
              pairs.map((pair) => pair.join(" ")),
            );
      answers.set(question, values);
    }
  }
  const variables = steps.at(-1)?.expect?.test.variables ?? {};
  return {
    answers,
    scores: Object.fromEntries(
      Object.entries(variables).map(([identifier, { base }]) => [
        identifier,
        base.float,
      ]),
    ),
  };
}
