/**
 * What the review of a completed attempt shows, which loads with the first
 * review shown, as `<provatia-review>` asks for it.
 */
import type {
  AttemptReview,
  QtiValue,
  ReviewedItem,
} from "@provatia/kernel-client";
import { html, nothing } from "lit";

import {
  heldFor,
  isNull,
  isSame,
  valuesOf,
} from "../content/response-values.js";
import type { LocaleWith } from "../locales/loaded-words.js";
import type { Locale } from "../locales/locale.js";
import type { ProvatiaReview } from "./review.js";

/** Responses of an item, by their identifiers. */
type Responses = Readonly<Record<string, QtiValue>>;

/** The QTI elements of an item's feedback. */
const FEEDBACK_ELEMENTS =
  "qti-feedback-block, qti-feedback-inline, qti-modal-feedback";

/** The QTI element of an item's feedback that explains the question. */
const EXPLANATION_ELEMENT = "qti-feedback-block";

/**
 * The feedback of the item `document` that `elements` selects, but for what
 * holds an interaction, as that of an adaptive item may, which is part of the
 * question.
 */
function feedbackIn(document: XMLDocument, elements: string): Element[] {
  return [...document.querySelectorAll(elements)].filter(
    (feedback) => feedback.querySelector("[response-identifier]") === null,
  );
}

/** The elements of `document` that the response `identifier` is bound to. */
function interactionsOf(document: XMLDocument, identifier: string): Element[] {
  return [...document.querySelectorAll("[response-identifier]")].filter(
    (element) => element.getAttribute("response-identifier") === identifier,
  );
}

/**
 * Whether each response of `correct` belongs to choice interactions of
 * `document`, whose choices tell what is correct.
 */
function isOfChoices(document: XMLDocument, correct: Responses): boolean {
  return Object.keys(correct).every((identifier) => {
    const interactions = interactionsOf(document, identifier);
    return (
      interactions.length > 0 &&
      interactions.every(
        ({ localName }) => localName === "qti-choice-interaction",
      )
    );
  });
}

/** Writes `words`, of the language `language`, on a line beneath `choice`. */
function write(choice: Element, words: string, language: string): void {
  let within = choice;
  for (const name of ["div", "strong", "small"]) {
    const element = choice.ownerDocument.createElementNS(
      choice.namespaceURI,
      name,
    );
    within.append(element);
    within = element;
  }
  within.textContent = words;
  choice.lastElementChild?.setAttribute("lang", language);
}

/**
 * Writes beneath each choice of `document` that is one of `responses`, or of
 * `correct`, which of them it is, in the words of `locale`.
 */
function markChoices(
  document: XMLDocument,
  responses: Responses,
  correct: Responses,
  { language, strings }: LocaleWith<"later">,
): void {
  const words = strings.later.review;
  for (const [identifier, value] of Object.entries(correct)) {
    const chosen = valuesOf(heldFor(responses, identifier), "identifier");
    const solutions = valuesOf(value, "identifier");
    for (const choice of interactionsOf(document, identifier).flatMap(
      (interaction) => [...interaction.children],
    )) {
      const name = choice.getAttribute("identifier");
      const isSolution = solutions.includes(name);
      if (chosen.includes(name)) {
        write(choice, isSolution ? words.right : words.response, language);
      } else if (isSolution) {
        write(choice, words.correct, language);
      }
    }
  }
}

/**
 * What two responses are compared by: a string composed, a pair without a
 * direction with its identifiers in one order, and the values of a list in one
 * order where it `isUnordered`, as the kernel compares them.
 */
function compared(value: QtiValue, isUnordered: boolean): unknown {
  const single = (type: string, each: unknown) => {
    const text = JSON.stringify(
      type === "pair" && Array.isArray(each) ? each.toSorted() : each,
    );
    return `${type} ${text.normalize("NFC")}`;
  };
  if ("list" in value) {
    const values = Object.entries(value.list ?? {}).flatMap(([type, each]) =>
      each.map((one: unknown) => single(type, one)),
    );
    return isUnordered ? values.toSorted() : values;
  }
  return "base" in value
    ? Object.entries(value.base ?? {}).map(([type, one]) => single(type, one))
    : value;
}

/**
 * Whether `responses` are `correct`, in whatever order the values of one of
 * the cardinality `multiple` in `document` were given.
 */
function isRight(
  document: XMLDocument,
  responses: Responses,
  correct: Responses,
): boolean {
  return Object.entries(correct).every(([identifier, solution]) => {
    const given = heldFor(responses, identifier);
    const isUnordered =
      document.querySelector(
        `qti-response-declaration[identifier="${CSS.escape(identifier)}"][cardinality="multiple"]`,
      ) !== null;
    return (
      given !== undefined &&
      isSame(compared(given, isUnordered), compared(solution, isUnordered))
    );
  });
}

/**
 * The item `document` as the candidate answered it, without the feedback
 * blocks that explain it, and its explanation: the item with those blocks
 * alone in its body, `undefined` where it has none.
 */
function explained(document: XMLDocument): {
  readonly answered: string;
  readonly explanation: string | undefined;
} {
  const serializer = new XMLSerializer();
  const blocks = feedbackIn(document, EXPLANATION_ELEMENT).filter(
    (block, _, all) =>
      !all.some((other) => other !== block && other.contains(block)),
  );
  const explanation = document.cloneNode(true) as XMLDocument;
  const body = explanation.querySelector("qti-item-body");
  if (blocks.length === 0 || body === null) {
    return {
      answered: serializer.serializeToString(document),
      explanation: undefined,
    };
  }
  body.replaceChildren(
    ...blocks.map((block) => explanation.importNode(block, true)),
  );
  for (const modal of explanation.querySelectorAll("qti-modal-feedback")) {
    modal.remove();
  }
  for (const block of blocks) {
    block.remove();
  }
  return {
    answered: serializer.serializeToString(document),
    explanation: serializer.serializeToString(explanation),
  };
}

/**
 * The item `markup` without its feedback, which the item as the candidate
 * answered it shows once already.
 */
function withoutFeedback(markup: string): string {
  const document = new DOMParser().parseFromString(markup, "application/xml");
  for (const feedback of feedbackIn(document, FEEDBACK_ELEMENTS)) {
    feedback.remove();
  }
  return new XMLSerializer().serializeToString(document);
}

/**
 * The state each portable custom interaction of `reviewed` last reported,
 * by the response it is bound to.
 */
function statesOf(reviewed: ReviewedItem): Readonly<Record<string, string>> {
  return Object.fromEntries(
    reviewed.portable_custom_interactions.flatMap(
      ({ response_identifier, state }) =>
        state === undefined ? [] : [[response_identifier, state]],
    ),
  );
}

/**
 * The correct responses of `reviewed`, where the review gives them and the
 * item has one: that of an essay is NULL.
 */
function correctResponses(reviewed: ReviewedItem): Responses | undefined {
  const correct = Object.entries(reviewed.correct_responses ?? {}).filter(
    ([, value]) => !isNull(value),
  );
  return correct.length === 0 ? undefined : Object.fromEntries(correct);
}

/** The number `value` holds, as a score, if it holds one. */
function score(value: QtiValue | undefined): number | undefined {
  const base = value !== undefined && "base" in value ? value.base : null;
  const number = base?.["float"] ?? base?.["integer"];
  return typeof number === "number" ? number : undefined;
}

/**
 * The question `number` of the test, which the review `shown` holds not,
 * and why.
 */
function leftOut(
  { language, strings }: Locale,
  number: number,
  reason: string,
) {
  return html`<li>
    <article part="item" aria-labelledby="item-${number}">
      <header lang=${language}>
        <h2 id="item-${number}">
          ${strings.progress.question({ first: number, last: number })}
        </h2>
        <p part="reason">${reason}</p>
      </header>
    </article>
  </li>`;
}

/**
 * The item `reviewed`, as the review `shown` shows it in the words of
 * `locale`.
 */
function itemShown(
  shown: ProvatiaReview,
  reviewed: ReviewedItem,
  locale: LocaleWith<"later">,
) {
  const { language } = locale;
  const { progress, later } = locale.strings;
  const strings = later.review;
  const { number } = reviewed;
  const isAwaited = reviewed.unsettled_outcomes?.includes("SCORE") ?? false;
  const scored = score(reviewed.outcomes?.["SCORE"]);
  const maximum = score(reviewed.outcomes?.["MAXSCORE"]);
  const document = new DOMParser().parseFromString(
    reviewed.markup,
    "application/xml",
  );
  const correct = correctResponses(reviewed);
  const isMarked = correct !== undefined && isOfChoices(document, correct);
  if (isMarked) {
    markChoices(document, reviewed.responses, correct, locale);
  }
  const isSolved =
    correct !== undefined && isRight(document, reviewed.responses, correct);
  const { answered, explanation } = explained(document);
  return html`<li>
    <article part="item" aria-labelledby="item-${number}">
      <header lang=${language}>
        <h2 id="item-${number}">
          ${progress.question({ first: number, last: reviewed.last_number ?? number })}
        </h2>
        ${isAwaited ? html`<p part="reason">${strings.awaitsMark}</p>` : nothing}
        ${
          scored === undefined
            ? nothing
            : html`<p part="score">${strings.score(scored, maximum)}</p>`
        }
      </header>
      ${
        isMarked || (correct === undefined && explanation === undefined)
          ? nothing
          : html`<h3 lang=${language}>
              ${isSolved ? strings.right : strings.response}
            </h3>`
      }
      <provatia-item
        .base=${shown.base}
        .markup=${answered}
        .stimuli=${reviewed.stimuli}
        .catalogCards=${reviewed.catalog_cards ?? []}
        .supports=${shown.supports}
        .responses=${reviewed.responses}
        .portableCustomInteractions=${reviewed.portable_custom_interactions}
        .states=${statesOf(reviewed)}
        .status=${"review"}
        .registry=${shown.registry}
        .locale=${locale}
        .readOnly=${true}
      ></provatia-item>
      ${
        correct === undefined || isMarked || isSolved
          ? nothing
          : html`<h3 lang=${language}>${strings.correct}</h3>
              <provatia-item
                .base=${shown.base}
                .markup=${withoutFeedback(reviewed.markup)}
                .catalogCards=${reviewed.catalog_cards ?? []}
                .supports=${shown.supports}
                .responses=${correct}
                .portableCustomInteractions=${reviewed.portable_custom_interactions}
                .status=${"solution"}
                .registry=${shown.registry}
                .locale=${locale}
                .readOnly=${true}
              ></provatia-item>`
      }
      ${
        explanation === undefined
          ? nothing
          : html`<h3 lang=${language}>${strings.explanation}</h3>
              <provatia-item
                .base=${shown.base}
                .markup=${explanation}
                .catalogCards=${reviewed.catalog_cards ?? []}
                .supports=${shown.supports}
                .responses=${{}}
                .status=${"review"}
                .registry=${shown.registry}
                .locale=${locale}
                .readOnly=${true}
              ></provatia-item>`
      }
    </article>
  </li>`;
}

/** What the review `shown` shows of `review`, in the words of `locale`. */
export function reviewContent(
  shown: ProvatiaReview,
  review: AttemptReview,
  locale: LocaleWith<"later">,
) {
  const strings = locale.strings.later.review;
  // Without a score on the page, none is missing from it.
  const isAwaiting =
    review.result_status === "pending_external_scoring" &&
    review.items.some(({ outcomes }) => outcomes !== undefined);
  const questions = [
    ...review.items.map((reviewed) => ({
      number: reviewed.number,
      template: itemShown(shown, reviewed, locale),
    })),
    ...review.not_presented.map((number) => ({
      number,
      template: leftOut(locale, number, strings.notOpened),
    })),
    ...review.not_reviewable.map((number) => ({
      number,
      template: leftOut(locale, number, strings.notShown),
    })),
  ].sort((one, other) => one.number - other.number);
  return html`<div part="review">
    <provatia-test-feedback
      .base=${shown.base}
      .feedback=${review.test_feedback}
      .catalogCards=${review.catalog_cards ?? []}
      .supports=${shown.supports}
      .registry=${shown.registry}
      .locale=${locale}
    ></provatia-test-feedback>
    ${
      isAwaiting
        ? html`<p class="provatia-notice" lang=${locale.language}>
            ${strings.awaitingMarks}
          </p>`
        : nothing
    }
    ${
      questions.length === 0
        ? nothing
        : html`<ol>
            ${questions.map(({ template }) => template)}
          </ol>`
    }
  </div>`;
}
