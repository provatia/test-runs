import { css, type CSSResultOrNative, html, nothing } from "lit";

import { CheckAnswersEvent, NavigateEvent } from "../events.js";
import type { ProvatiaProgress } from "./progress.js";
import { type ItemQuestions, nameOf } from "./questions.js";

/** The styles of the list, which `<provatia-progress>` adopts to show it. */
export const QUESTION_LIST_STYLES: readonly CSSResultOrNative[] = [
  css`
    /* Above the navigation that holds the progress, in its middle, and no
     wider than the narrowest screen leaves beside its edges. */
    [part="list"] {
      display: grid;
      position: absolute;
      z-index: 1;
      inset-block-end: calc(100% + var(--provatia-semantic-space-gap-medium));
      inset-inline: 0;
      box-sizing: border-box;
      width: calc(
        var(--provatia-semantic-size-column) - 2 *
          var(--provatia-semantic-space-inset-control-wide)
      );
      max-width: 100%;
      max-height: calc(9 * var(--provatia-semantic-size-target));
      gap: var(--provatia-semantic-space-gap-medium);
      margin-inline: auto;
      padding: var(--provatia-semantic-space-inset-control);
      overflow-y: auto;
    }
    /* Below it where the screen has no room above. */
    [part="list"][data-below] {
      inset-block: calc(100% + var(--provatia-semantic-space-gap-medium)) auto;
    }
    /* A column has room for a number of three digits, however large. */
    ol {
      display: grid;
      grid-template-columns: repeat(
        auto-fill,
        max(
          var(--provatia-semantic-size-target),
          2 * var(--provatia-semantic-font-size-body)
        )
      );
      justify-content: space-between;
      gap: var(--provatia-semantic-space-gap-small);
      margin: 0;
      padding: 0;
      list-style: none;
    }
    li[data-titled] {
      grid-column: 1 / -1;
      overflow-wrap: anywhere;
    }
    /* Room for the words of two numbers of three digits, and a flag. */
    li[data-several] {
      grid-column: span 3;
    }
    p {
      margin: 0;
      color: var(--provatia-semantic-color-text-muted);
      font-size: var(--provatia-semantic-font-size-small);
    }
    .foot {
      display: flex;
      flex-wrap: wrap;
      align-items: center;
      justify-content: space-between;
      gap: var(--provatia-semantic-space-gap-small);
    }
    .question {
      position: relative;
      width: 100%;
      padding: 0;
      border-color: var(--provatia-semantic-color-border-default);
    }
    /* An answered question steps back, with the labels of its choices
     under its number, or a tick beside it; what is open keeps its edge,
     with how many are answered of an item of several, once one is.
     The labels are drawn, so that the control's name holds the number it
     shows and says the labels in words. \`:where\` leaves the look of an
     unavailable button the last word. */
    .question[data-choices] {
      display: flex;
      flex-direction: column;
      align-items: center;
      justify-content: center;
      gap: 0;
      line-height: var(--provatia-semantic-font-line-height-heading);
    }
    .question:where([data-answered]) {
      border-color: transparent;
      background: var(--provatia-semantic-color-surface-sunken);
      color: var(--provatia-semantic-color-text-muted);
    }
    .question[data-answered]:not([data-choices])::after {
      position: absolute;
      inset-block-end: var(--provatia-semantic-size-border-selected);
      inset-inline-end: var(--provatia-semantic-size-border-selected);
      width: calc(0.6 * var(--provatia-semantic-size-icon));
      height: calc(0.6 * var(--provatia-semantic-size-icon));
      background: var(--provatia-semantic-color-text-muted);
      clip-path: polygon(10% 50%, 24% 38%, 42% 58%, 78% 18%, 90% 30%, 42% 82%);
      content: "";
    }
    .question[data-choices]::after {
      max-width: 100%;
      overflow: hidden;
      font-size: var(--provatia-semantic-font-size-small);
      font-weight: var(--provatia-semantic-font-weight-heading);
      text-overflow: ellipsis;
      white-space: nowrap;
      content: attr(data-choices);
    }
    /* An item that asks for no answer has neither the edge of an open
     question nor the tick of an answered one. */
    .question:where([data-without-interaction]) {
      border-color: transparent;
      color: var(--provatia-semantic-color-text-muted);
    }
    .question[aria-current] {
      border-color: var(--provatia-semantic-color-selected-border);
      box-shadow: inset 0 0 0 var(--provatia-semantic-size-border-default)
        var(--provatia-semantic-color-selected-border);
    }
    .question:where([aria-current]) {
      color: var(--provatia-semantic-color-text-default);
    }
    .question[data-flagged]::before {
      position: absolute;
      inset-block-start: var(--provatia-semantic-size-border-selected);
      inset-inline-end: var(--provatia-semantic-size-border-selected);
      box-sizing: border-box;
      width: calc(0.6 * var(--provatia-semantic-size-icon));
      height: calc(0.6 * var(--provatia-semantic-size-icon));
      border: var(--provatia-semantic-size-border-default) solid
        var(--provatia-semantic-color-text-default);
      border-radius: 50%;
      background: var(--provatia-semantic-color-highlight);
      content: "";
    }
    @media (forced-colors: active) {
      .question[data-answered]:not([data-choices])::after {
        background: ButtonText;
      }
      .question[aria-current] {
        border: var(--provatia-semantic-size-border-selected) solid Highlight;
      }
      .question[data-flagged]::before {
        background: Highlight;
      }
    }
  `,
];

/** The keys that move the focus in the list, by questions or by rows. */
const STEPS: Readonly<Record<string, readonly ["question" | "row", number]>> = {
  ArrowRight: ["question", 1],
  ArrowLeft: ["question", -1],
  ArrowDown: ["row", 1],
  ArrowUp: ["row", -1],
};

/**
 * The nearest of `questions` to `from` in the row after its own, or before it
 * where `step` is -1. A row holds fewer where an item is wider.
 */
function inNextRow(
  questions: readonly HTMLElement[],
  from: HTMLElement,
  step: number,
): HTMLElement | undefined {
  const tops = [...new Set(questions.map(({ offsetTop }) => offsetTop))];
  const top = tops[tops.indexOf(from.offsetTop) + step];
  const distance = ({ offsetLeft, offsetWidth }: HTMLElement) =>
    Math.abs(
      offsetLeft + offsetWidth / 2 - from.offsetLeft - from.offsetWidth / 2,
    );
  return questions
    .filter(({ offsetTop }) => offsetTop === top)
    .sort((one, other) => distance(one) - distance(other))[0];
}

/** Moves the focus among the questions, or leaves the list at Escape. */
function onKey(event: KeyboardEvent, leave: () => void): void {
  if (event.key === "Escape") {
    event.stopPropagation();
    leave();
    return;
  }
  const list = event.currentTarget as HTMLElement;
  const step = STEPS[event.key];
  const questions = [...list.querySelectorAll<HTMLElement>(".question")];
  const from = event.target as HTMLElement;
  const place = questions.indexOf(from);
  if (step === undefined || place === -1) {
    return;
  }
  event.preventDefault();
  const [unit, count] = step;
  const direction = list.matches(":dir(rtl)") ? -1 : 1;
  const next =
    unit === "row"
      ? inNextRow(questions, from, count)
      : questions[place + count * direction];
  if (next !== undefined) {
    for (const question of questions) {
      question.tabIndex = question === next ? 0 : -1;
    }
    next.focus();
  }
}

/**
 * The list of the questions `listed` of `progress`, of which `done` are
 * answered and `open`, which ask for an answer, are not. `leave` is given the
 * event of what the candidate chooses in it, or nothing where they close it.
 */
export function questionList(
  progress: ProvatiaProgress,
  listed: readonly ItemQuestions[],
  [done, open]: readonly [number, number],
  leave: (event?: Event) => void,
) {
  const { chosenLabels, position, busy, locale } = progress;
  const { progress: words, navigation } = locale.strings;
  const withoutInteraction = new Set(progress.withoutInteraction);
  const flaggedItems = new Set(progress.flagged);
  const choices = new Intl.ListFormat(locale.language);
  return html`<div
    part="list"
    id="list"
    class="provatia-floating"
    role="group"
    aria-label=${words.list}
    @keydown=${(event: KeyboardEvent) => onKey(event, leave)}
  >
    <ol>
      ${listed.map((questions) => {
        const { item, title, count, answered } = questions;
        const asks = count > 0 && !withoutInteraction.has(item);
        const isAnswered = asks && answered === count;
        const isBegun = asks && answered > 0 && !isAnswered;
        const isFlagged = flaggedItems.has(item);
        const labels = isAnswered ? (chosenLabels[item] ?? []) : [];
        return html`<li
          ?data-several=${count > 1}
          ?data-titled=${title !== undefined}
        >
          <button
            class="provatia-button question"
            data-item=${item}
            ?data-answered=${isAnswered}
            ?data-without-interaction=${!asks}
            ?data-flagged=${isFlagged}
            data-choices=${
              labels.length > 0
                ? labels.join(",")
                : isBegun
                  ? `${String(answered)}/${String(count)}`
                  : nothing
            }
            tabindex=${item === position ? "0" : "-1"}
            aria-current=${item === position ? "true" : nothing}
            aria-disabled=${busy ? "true" : nothing}
            aria-label=${[
              nameOf(questions, words),
              ...(asks
                ? [
                    labels.length > 0
                      ? words.answeredWith(choices.format(labels))
                      : isBegun
                        ? words.answered(answered, count)
                        : isAnswered
                          ? words.states.answered
                          : words.states.unanswered,
                  ]
                : []),
              ...(isFlagged ? [words.states.flagged] : []),
            ].join(", ")}
            @click=${() => leave(new NavigateEvent({ move: "item", item }))}
          >
            ${title ?? words.numbers(questions)}
          </button>
        </li>`;
      })}
    </ol>
    <div class="foot">
      <p>
        <bdi> ${words.answered(done, done + open)}</bdi>
      </p>
      <button
        part="check"
        class="provatia-button"
        aria-disabled=${busy ? "true" : nothing}
        @click=${() => leave(new CheckAnswersEvent())}
      >
        ${navigation.check}
      </button>
    </div>
  </div>`;
}
