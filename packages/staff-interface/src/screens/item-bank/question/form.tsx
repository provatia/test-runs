/**
 * The fields of a question: its text, its answers, and what it gives, with
 * the rest behind its name and its value.
 */
import "./question.css";
import { type ReactNode, useEffect, useRef } from "react";

import { Checkbox, Notice } from "../../../components/index.ts";
import { Details } from "../../../forms/form.tsx";
import { itemBankStrings } from "../../../locales/item-bank/strings.ts";
import { questionStrings } from "../../../locales/question/strings.ts";
import { hush } from "../../../toast.tsx";
import { TopicField } from "../topic.tsx";
import { AidsOf } from "./aids-fields.tsx";
import { type Fault, hasPoints, placeOf } from "./answers/asked.ts";
import { AskedFields, Loading } from "./answers/asked-fields.tsx";
import { ROWS } from "./answers/fields.tsx";
import { LookOfAnswers } from "./answers/look-fields.tsx";
import { rightAnswers } from "./answers/right-answers.ts";
import { PointsField } from "./answers/rows.tsx";
import { type Draft, questionsIn } from "./draft.ts";
import { faultsIn } from "./faults.ts";
import { FilesOf } from "./files.tsx";
import { LanguageField } from "./language-field.tsx";
import { TextEditor } from "./text/text-editor.tsx";
import { isBlank } from "./words.ts";

/** What a press found missing. */
export interface Missing {
  /** What the press would have done. */
  readonly press: "save" | "preview";
  readonly faults: readonly Fault[];
}

/** Gives the focus to the field that `fault` is of. */
function leadTo({ kind, at }: Fault): void {
  const field = document
    .getElementById(at)
    ?.querySelector<HTMLElement>(
      kind === "description"
        ? ".staff-text-description [aria-invalid='true']"
        : "[data-invalid] button, [contenteditable='true'], input:not([type='file']), select, .provatia-row-actions button:not([aria-disabled='true'])",
    );
  const holder = field?.closest("details");
  if (holder != null) {
    holder.open = true;
  }
  field?.focus();
}

/** Says what is missing, each a link to its field, and takes the focus. */
export function MissingSummary({
  said,
  faults,
}: {
  /** What did not happen, and how many are missing. */
  readonly said: string;
  readonly faults: readonly Fault[];
}): ReactNode {
  const words = questionStrings.useStrings();
  const summary = useRef<HTMLDivElement>(null);
  useEffect(() => {
    summary.current?.focus();
    hush();
  }, [faults]);
  return (
    <div ref={summary} tabIndex={-1}>
      <Notice tone="error">
        <p className="staff-question-missing">{said}</p>
        <ul className="staff-question-missing">
          {faults.map((fault) => (
            <li key={`${fault.kind} ${fault.at}`}>
              <a
                href={`#${fault.at}`}
                onClick={(event) => {
                  event.preventDefault();
                  leadTo(fault);
                }}
              >
                {fault.part === undefined
                  ? words.missing[fault.kind]
                  : words.missingIn(fault.part, words.missing[fault.kind])}
              </a>
            </li>
          ))}
        </ul>
      </Notice>
    </div>
  );
}

/** A text beside the question, said to be written or not until opened. */
function WrittenText({
  draft,
  name,
  description,
  isChecked,
  onChange,
}: {
  readonly draft: Draft;
  readonly name: "explanation" | "instructions";
  readonly description: string;
  readonly isChecked: boolean;
  readonly onChange: (change: Partial<Draft>) => void;
}): ReactNode {
  const words = questionStrings.useStrings();
  const { [name]: text, language } = draft;
  return (
    <Details
      label={words[name]}
      value={isBlank(text) ? words.none : words.isWritten}
      refusal={undefined}
    >
      <div id={placeOf(name)}>
        <TextEditor
          label={words[name]}
          description={description}
          language={language}
          isChecked={isChecked}
          value={text}
          onChange={(changed) => {
            onChange({ [name]: changed });
          }}
        />
      </div>
    </Details>
  );
}

/**
 * How many questions `draft` stands for, where it has several answers or was
 * saved as several questions.
 */
function CountsAs({
  draft,
  onChange,
}: {
  readonly draft: Draft;
  readonly onChange: (change: Partial<Draft>) => void;
}): ReactNode {
  const { standsFor: words } = questionStrings.useStrings();
  const answers = rightAnswers(draft);
  const questions = questionsIn(draft);
  const isOther = questions !== 1 && questions !== answers;
  return answers < 2 && !isOther ? null : (
    <Details
      label={words.title}
      value={
        isOther
          ? words.questionsFor(questions, answers)
          : words.questions(questions)
      }
      refusal={undefined}
    >
      <Checkbox
        label={words.each}
        description={isOther ? words.keeps(questions) : words.eachDescription}
        isSelected={draft.isQuestionEach === true}
        onChange={(isQuestionEach) => {
          onChange({ isQuestionEach });
        }}
      />
    </Details>
  );
}

/** The fields of `draft`. */
export function QuestionFields({
  draft,
  missing,
  onChange,
  onStoring,
}: {
  readonly draft: Draft;
  readonly missing: Missing | undefined;
  readonly onChange: (change: Partial<Draft>) => void;
  /** Tells whether a file of it is on its way. */
  readonly onStoring: (isStoring: boolean) => void;
}): ReactNode {
  const words = questionStrings.useStrings();
  const { itemBank } = itemBankStrings.useStrings();
  const faults = faultsIn(missing?.faults, words);
  const { kind, language, topic } = draft;
  const Rows = ROWS[kind];
  const props = {
    draft,
    isScored: true,
    place: placeOf,
    faults,
    onChange,
  };
  const ofTexts = { draft, isChecked: faults.isChecked, onChange };
  const isTopicRefused =
    missing?.faults.some((fault) => fault.kind === "topic") === true;
  return (
    <FilesOf
      root={draft.root}
      path={draft.path}
      onRoot={(root) => {
        onChange({ root });
      }}
      onStoring={onStoring}
    >
      <AidsOf
        aids={draft.aids}
        onChange={(aids) => {
          onChange({ aids });
        }}
      >
        <AskedFields {...props} prefix="" />
      </AidsOf>
      <div className="staff-question-points">
        {hasPoints(draft) ? <PointsField {...props} /> : null}
        <div id={placeOf("topic")}>
          <TopicField
            value={topic}
            errorMessage={
              isTopicRefused ? itemBank.topicRules["/topic"] : undefined
            }
            onChange={(changed) => {
              onChange({ topic: changed });
            }}
          />
        </div>
      </div>
      <div>
        <WrittenText
          {...ofTexts}
          name="explanation"
          description={words.explanationDescription}
        />
        <Loading>
          <Rows {...props} />
        </Loading>
        <CountsAs draft={draft} onChange={onChange} />
        <LookOfAnswers {...props} />
        <WrittenText
          {...ofTexts}
          name="instructions"
          description={words.instructionsDescription}
        />
        <LanguageField
          value={language}
          onChange={(chosen) => {
            onChange({ language: chosen });
          }}
        />
      </div>
    </FilesOf>
  );
}
