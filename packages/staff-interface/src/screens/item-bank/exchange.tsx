/**
 * The screen that exchanges questions of a test that was imported or made
 * from a template, whose next version then holds them in the same places
 * (`specs/platform/staff-interface` "Exchanging questions on the screen").
 */
import type {
  ExchangedTest,
  ListedContent,
  PlacedQuestion,
  QuestionsOfTest,
} from "@provatia/platform-client";
import { type ReactNode, useCallback, useMemo, useState } from "react";

import { useLoaded } from "../../api/loading.ts";
import { useOperation } from "../../api/operation.ts";
import { errorAt, RefusalNotice, RefusedGroup } from "../../api/refusal.tsx";
import { Button, Notice, OrderedRows, Row } from "../../components/index.ts";
import { Restorable, useSentDraft } from "../../forms/drafts.tsx";
import { useRefusalFocus } from "../../forms/form.tsx";
import { QuestionNote } from "../../lists/question-note.tsx";
import { itemBankStrings } from "../../locales/item-bank/strings.ts";
import { useStrings } from "../../locales/localization.tsx";
import { Page } from "../../navigation/page.tsx";
import { useNavigate } from "../../navigation/routing.tsx";
import { useToast } from "../../toast.tsx";
import { type Replacement, ReplacementPicker } from "./replacement.tsx";

/** The questions that take a place, by the place. */
type Exchanged = Readonly<Record<string, Replacement>>;

/** An exchange of nothing. */
const NOTHING: Exchanged = {};

/** The identifier of the button that exchanges the question in `place`. */
const buttonOf = (place: string) => `exchange-${place}`;

/** The questions of a section, each with the one that takes its place. */
function SectionQuestions({
  label,
  questions,
  exchanged,
  onExchange,
  onPutBack,
}: {
  readonly label: string;
  readonly questions: readonly PlacedQuestion[];
  readonly exchanged: Exchanged;
  readonly onExchange: (question: PlacedQuestion) => void;
  readonly onPutBack: (question: PlacedQuestion) => void;
}): ReactNode {
  const { exchange: words } = itemBankStrings.useStrings();
  const rows = useMemo(
    () => questions.map((held) => ({ held, taking: exchanged[held.place] })),
    [questions, exchanged],
  );
  const row = useCallback(
    ({ held, taking }: (typeof rows)[number]) => {
      const { title, points } = taking ?? held;
      return (
        <Row
          title={title}
          actions={
            held.exchangeable ? (
              <>
                {taking === undefined ? null : (
                  <Button
                    label={words.putBackTitle(held.title)}
                    variant="text"
                    onPress={() => {
                      onPutBack(held);
                    }}
                  >
                    {words.putBack}
                  </Button>
                )}
                <Button
                  id={buttonOf(held.place)}
                  label={words.exchangeTitle(title)}
                  onPress={() => {
                    onExchange(held);
                  }}
                >
                  {words.exchange}
                </Button>
              </>
            ) : undefined
          }
        >
          <QuestionNote question={taking ?? held}>
            {points === undefined ? undefined : words.points(points)}
          </QuestionNote>
          {taking === undefined ? null : (
            <div>
              {taking.item === held.item
                ? words.laterVersion(taking.version, held.version)
                : words.inPlaceOf(held.title)}
            </div>
          )}
          {taking === undefined || held.points !== undefined ? null : (
            <div>{words.notCompared}</div>
          )}
        </Row>
      );
    },
    [words, onExchange, onPutBack],
  );
  return (
    <OrderedRows label={label} rows={rows} rowKey={({ held }) => held.place}>
      {row}
    </OrderedRows>
  );
}

/** The questions `held` of `test`, and what is exchanged of them. */
function Exchange({
  draftKey,
  test,
  held,
  onChanged,
}: {
  /** The key the exchange is kept under while it is not sent. */
  readonly draftKey: string;
  readonly test: ListedContent;
  readonly held: QuestionsOfTest;
  /** Reads the test again, which somebody else has changed. */
  readonly onChanged: () => void;
}): ReactNode {
  const { exchange: words, assembly } = itemBankStrings.useStrings();
  const sending = useOperation();
  const { draft, setDraft, isSaving, save } = useSentDraft(draftKey, NOTHING);
  /** The place for which another question is sought. */
  const [sought, setSought] = useState<PlacedQuestion>();
  /** The titles of the questions sent last, in their order. */
  const [sent, setSent] = useState<readonly string[]>([]);
  const navigate = useNavigate();
  const say = useToast();
  const shown = useRefusalFocus<HTMLDivElement>(sending.refusal);
  const next = held.version + 1;

  const questions = useMemo(
    () =>
      held.parts.flatMap(({ sections }) =>
        sections.flatMap((section) => section.questions),
      ),
    [held],
  );
  // What a place holds by now, as a colleague may have put it there, is no
  // exchange.
  const exchanged = useMemo<Exchanged>(
    () =>
      Object.fromEntries(
        questions.flatMap(({ place, item, version }) => {
          const taking = draft[place];
          return taking === undefined ||
            (taking.item === item && taking.version === version)
            ? []
            : [[place, taking]];
        }),
      ),
    [questions, draft],
  );
  const count = Object.keys(exchanged).length;
  const taken = useMemo(
    () =>
      new Set(
        [...questions, ...Object.values(exchanged)].map(({ item }) => item),
      ),
    [questions, exchanged],
  );

  const putBack = useCallback(
    ({ place, title }: PlacedQuestion) => {
      // The button pressed goes, and the focus with it.
      document.getElementById(buttonOf(place))?.focus();
      setDraft((before) => {
        const left = Object.entries(before).filter(([key]) => key !== place);
        return left.length === 0 ? NOTHING : Object.fromEntries(left);
      });
      say(words.isPutBack(title));
    },
    [setDraft, say, words],
  );

  const send = async () => {
    const answer = await sending.answerTo<ExchangedTest>(
      "POST",
      `/v1/tests/${test.id}/question-exchanges`,
      {
        body: {
          version: held.version,
          questions: Object.entries(exchanged).map(
            ([place, { item, version }]) => ({ place, item, version }),
          ),
        },
      },
    );
    if (answer?.ok === true) {
      say(words.saved(next));
      navigate(`/item-bank/${test.id}`);
    } else if (answer?.problem?.code === "test_changed") {
      onChanged();
    }
    return answer?.ok === true;
  };

  const { refusal } = sending;
  const none =
    count > 0
      ? undefined
      : errorAt(refusal, { "/questions": words.none }, "/questions")
          .errorMessage;
  const Heading = held.parts.length === 1 ? "h2" : "h3";
  const parts = held.parts.map((part, index) => {
    const sections = part.sections
      .filter((section) => section.questions.length > 0)
      .map((section) => (
        <section key={section.identifier} className="staff-section">
          <Heading>{section.title}</Heading>
          {section.questions.some(({ exchangeable }) => !exchangeable) ? (
            <p>{words.ofQuestionSet}</p>
          ) : null}
          <SectionQuestions
            label={section.title}
            questions={section.questions}
            exchanged={exchanged}
            onExchange={setSought}
            onPutBack={putBack}
          />
        </section>
      ));
    return held.parts.length === 1 ? (
      sections
    ) : (
      <section key={index} className="staff-section">
        <h2>{part.title ?? part.identifier}</h2>
        {sections}
      </section>
    );
  });
  return (
    <div ref={shown} className="staff-section">
      <div className="staff-section" inert={isSaving}>
        {parts}
      </div>
      {none === undefined ? (
        <>
          <p>{words.count(count)}</p>
          <RefusalNotice
            refusal={
              count === 0 && refusal?.problem?.code !== "test_changed"
                ? undefined
                : refusal
            }
            rules={{
              ...words.refusals,
              ...Object.fromEntries(
                sent.map((title, index) => [
                  `/questions/${String(index)}/item`,
                  words.notTaken(title),
                ]),
              ),
            }}
            isAlone
          />
        </>
      ) : (
        <RefusedGroup>{none}</RefusedGroup>
      )}
      {isSaving ? <Notice>{assembly.sending}</Notice> : null}
      <Button
        variant="primary"
        onPress={() => {
          if (count === 0) {
            sending.refuse("/questions");
          } else {
            setSent(Object.values(exchanged).map(({ title }) => title));
            save(send);
          }
        }}
      >
        {assembly.submitRevision(next)}
      </Button>
      {sought === undefined ? null : (
        <ReplacementPicker
          held={sought}
          taken={taken}
          onUse={(taking) => {
            if (count === 0) {
              // What was refused was that nothing is exchanged.
              sending.refuse();
            }
            setDraft((before) => ({ ...before, [sought.place]: taking }));
            setSought(undefined);
            say(
              taking.item === sought.item
                ? words.laterVersion(taking.version, sought.version)
                : words.takesPlace(taking.title, sought.title),
            );
          }}
          onCancel={() => {
            setSought(undefined);
          }}
        />
      )}
    </div>
  );
}

/** The screen that exchanges questions of the test `id`. */
export function ExchangedQuestions({ id }: { readonly id: string }): ReactNode {
  const strings = useStrings();
  const { exchange: words } = itemBankStrings.useStrings();
  const draftKey = `exchange ${id}`;
  const test = useLoaded<ListedContent>(`/v1/content/${id}`);
  const held = useLoaded<QuestionsOfTest>(`/v1/tests/${id}/questions`);
  const parent = {
    to: `/item-bank/${id}`,
    title: test.value?.title ?? strings.areas.itemBank,
  };
  const refusal = test.refusal ?? held.refusal;
  return test.value === undefined || held.value === undefined ? (
    refusal === undefined ? null : (
      <Page title={words.offer} parent={parent}>
        <RefusalNotice refusal={refusal} rules={words.refusals} />
      </Page>
    )
  ) : (
    <Page
      title={words.offer}
      parent={parent}
      lead={<p>{words.purpose(held.value.version + 1)}</p>}
    >
      <Restorable draftKey={draftKey}>
        <Exchange
          draftKey={draftKey}
          test={test.value}
          held={held.value}
          onChanged={held.reload}
        />
      </Restorable>
    </Page>
  );
}
