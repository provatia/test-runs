/**
 * The screen of a section of a test template: what an author has chosen for
 * it, the points that gives beside those it asks for, and where others are
 * found (`specs/platform/staff-interface/tests` "Filling a template").
 */
import "./new-test.css";
import type {
  ListedContent,
  QuestionSetVersion,
  TemplateSection,
  TestTemplate,
} from "@provatia/platform-client";
import {
  type ReactNode,
  useCallback,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";

import { useLoaded } from "../../../api/loading.ts";
import type { Refusal } from "../../../api/refusal.tsx";
import {
  Button,
  Highlight,
  OrderedList,
  Row,
  Rows,
  withMoved,
} from "../../../components/index.ts";
import { useDraft } from "../../../forms/drafts.tsx";
import { measuredAs } from "../../../in-place.ts";
import { useKindNames } from "../../../lists/kind-names.ts";
import {
  itemBankStrings,
  newTestStrings,
} from "../../../locales/part-strings.ts";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import { ActionLink } from "../../../navigation/routing.tsx";
import { useStableCallback } from "../../../stable-callback.ts";
import { useToast } from "../../../toast.tsx";
import { areAlike, useMustGive } from "../answer-points.ts";
import { ItemPicker, type Taking } from "../picking/item-picker.tsx";
import { SetPicker } from "../picking/set-picker.tsx";
import { useFacts, useKindNote, useLackWords } from "./facts.ts";
import {
  choose,
  type Chosen,
  chosenFor,
  chosenOf,
  draftKeyOf,
  EMPTY,
  fill,
  type Filled,
  hasUnknown,
  isScoredAs,
  isSet,
  lackOf,
  placesTaken,
  pointsIn,
  sectionsOf,
} from "./filled.ts";
import { useRenewal } from "./renewal.ts";

const sumRef = measuredAs("--staff-sum");

/** Why nothing is shown of a section that the template does not have. */
const NO_SECTION: Refusal = {
  ok: false,
  status: 404,
  problem: {
    type: "about:blank",
    title: "Not Found",
    status: 404,
    code: "not_found",
    detail: "the template has no such section",
  },
};

/** What is said of a question, but for what is not. */
function joined(...said: readonly (string | undefined)[]): string {
  return said.filter(Boolean).join(" \u00b7 ");
}

/** Whether the places of `section` count each as often as it says. */
function isWeighted({ places = [] }: TemplateSection): boolean {
  return places.some(({ weight }) => weight !== 1);
}

/** What is chosen for `section`, in order, each moved and taken out. */
function ChosenList({
  section,
  chosen,
  onChange,
  onRemove,
}: {
  readonly section: TemplateSection;
  readonly chosen: readonly Chosen[];
  readonly onChange: (chosen: readonly Chosen[]) => void;
  readonly onRemove: (removed: Chosen) => void;
}): ReactNode {
  const { order } = useStrings();
  const namesOf = useKindNames();
  const { assembly, answers } = itemBankStrings.useStrings();
  const { section: words, template } = newTestStrings.useStrings();
  const kindNote = useKindNote(section);
  const mustGive = useMustGive();
  return (
    <OrderedList<Chosen>
      label={assembly.itemsOf(section.title)}
      items={chosen}
      itemKey={({ id }) => id}
      itemName={({ title }) => title}
      moveUpLabel={order.moveUp}
      moveDownLabel={order.moveDown}
      movedText={order.movedTo}
      onMove={(from, to) => onChange(withMoved(chosen, from, to))}
    >
      {(each, index) => {
        const before = placesTaken(chosen.slice(0, index));
        return (
          <>
            <div className="staff-entry-name">
              <p>{each.title}</p>
              <div className="provatia-row-note">
                {each.isGone === true ? (
                  <Highlight>{template.isGone}</Highlight>
                ) : (
                  joined(
                    isWeighted(section)
                      ? words.place(
                          before + 1,
                          section.places?.[before]?.weight ?? 1,
                        )
                      : undefined,
                    isSet(each)
                      ? template.count(each.questions)
                      : namesOf(each.kinds ?? []),
                    words.points(each.points),
                    hasUnknown([each]) ? answers.areUnknown : undefined,
                    kindNote(each.kinds),
                  )
                )}
              </div>
              {isScoredAs(section, each) ? null : (
                <Highlight>
                  {words.scoresOtherwise(mustGive([section.answer_points]))}
                </Highlight>
              )}
            </div>
            <Button
              label={assembly.removeItem(each.title)}
              variant="text"
              onPress={() => onRemove(each)}
            >
              {assembly.remove}
            </Button>
          </>
        );
      }}
    </OrderedList>
  );
}

/** The places of `section` that `chosen` leaves free, and what each asks. */
function FreePlaces({
  section,
  chosen,
}: {
  readonly section: TemplateSection;
  readonly chosen: readonly Chosen[];
}): ReactNode {
  const { section: words } = newTestStrings.useStrings();
  const taken = placesTaken(chosen);
  const free = (section.places ?? [])
    .map((place, index) => ({ ...place, number: index + 1 }))
    .slice(taken);
  const [first] = free;
  return first === undefined ? null : isWeighted(section) ? (
    <Rows
      label={words.freePlaces}
      rows={free}
      rowKey={({ number }) => String(number)}
    >
      {({ number, weight, points }) => (
        <Row title={words.place(number, weight)}>{words.asksFor(points)}</Row>
      )}
    </Rows>
  ) : (
    <p>{words.free(free.length, first.points)}</p>
  );
}

/** The section `section` of the test of `template`. */
function SectionOfTemplate({
  template,
  section,
}: {
  readonly template: TestTemplate;
  readonly section: TemplateSection;
}): ReactNode {
  const { assembly, answers: ofAnswers } = itemBankStrings.useStrings();
  const { section: words, template: ofTemplate } = newTestStrings.useStrings();
  const mustGive = useMustGive();
  const lackWords = useLackWords();
  const kindNote = useKindNote(section);
  const say = useToast();
  const [filled, setFilled] = useDraft<Filled>(draftKeyOf(template.id), EMPTY);
  useRenewal(filled, setFilled);
  const [isOfSets, setIsOfSets] = useState(false);
  const chosen = chosenFor(filled, section);
  const lack = lackOf(section, chosen);
  const { places, answer_points: ofAnswer } = section;
  const pointsOfPlace = places?.[0]?.points;
  // A set may have grown past the places since it was chosen.
  const free = places && Math.max(0, places.length - placesTaken(chosen));

  const change = (made: (before: readonly Chosen[]) => readonly Chosen[]) => {
    setFilled((before) => fill(before, section, made));
  };

  // A button that added or took out something may go with it: the focus goes
  // to what the section has then, which stays in view.
  const sum = useRef<HTMLDivElement>(null);
  const isChanged = useRef(false);
  useLayoutEffect(() => {
    if (isChanged.current) {
      isChanged.current = false;
      if (document.activeElement === document.body) {
        sum.current?.focus({ preventScroll: true });
      }
    }
  }, [filled]);
  const add = (added: readonly Chosen[]) => {
    isChanged.current = true;
    setFilled((before) => choose(before, section, added));
  };
  const remove = useStableCallback(
    ({ id, title }: Pick<Chosen, "id" | "title">) => {
      const at = chosen.findIndex((held) => held.id === id);
      const removed = chosen.slice(at, at + 1);
      isChanged.current = true;
      change((before) => before.filter((held) => held.id !== id));
      say(assembly.removed(title), () => {
        setFilled((before) => choose(before, section, removed, at));
      });
    },
  );

  /** The section that each content object is chosen for, by identifier. */
  const usedIn = useMemo(
    () =>
      new Map(
        sectionsOf(template).flatMap((held) =>
          chosenFor(filled, held).map(({ id }) => [id, held] as const),
        ),
      ),
    [template, filled],
  );
  const taken = new Set(usedIn.keys());
  const takingOf = useCallback(
    ({
      id,
      points,
      answer_points: answers = [],
      question_kinds: kinds,
    }: ListedContent): Taking => {
      const user = usedIn.get(id);
      const given = points === undefined ? undefined : words.points(points);
      const not = (why: string): Taking => ({
        press: "none",
        said: joined(given, why),
      });
      if (user !== undefined && user !== section) {
        return not(words.usedIn(user.title));
      }
      if (points === undefined) {
        return not(words.noPoints);
      }
      if (pointsOfPlace !== undefined && points !== pointsOfPlace) {
        return not(words.otherPoints(pointsOfPlace));
      }
      const unknown = answers.length === 0 ? ofAnswers.areUnknown : undefined;
      if (user === section) {
        return {
          press: "remove",
          said: joined(given, words.isChosen, unknown, kindNote(kinds)),
        };
      }
      return areAlike(answers, [ofAnswer])
        ? {
            press: free === 0 ? "none" : "add",
            said: joined(given, unknown, kindNote(kinds)),
          }
        : not(mustGive([ofAnswer]));
    },
    [
      usedIn,
      section,
      words,
      ofAnswers,
      pointsOfPlace,
      ofAnswer,
      free,
      kindNote,
      mustGive,
    ],
  );
  const barOf = (
    { title, answer_points: answers = [] }: ListedContent,
    { points, question_set: { items, select } }: QuestionSetVersion,
  ) => {
    if (select !== undefined && select < items.length) {
      return words.someOfSet(title, select, items.length);
    }
    if (points === undefined) {
      return words.setWithoutPoints(title);
    }
    if (
      pointsOfPlace !== undefined &&
      points !== pointsOfPlace * items.length
    ) {
      return words.setOfOtherPoints(title, pointsOfPlace);
    }
    if (!areAlike(answers, [ofAnswer])) {
      return words.setScoredOtherwise(title, mustGive([ofAnswer]));
    }
    return free !== undefined && items.length > free
      ? words.tooLongSet(title, items.length, free)
      : undefined;
  };

  // The page of pasted questions gives them back to the section it is told.
  const pasted = new URLSearchParams({
    template: template.id,
    section: section.qti_identifier,
    points: String(pointsOfPlace ?? section.points / section.question_count),
    ...(ofAnswer.least < 0 && { wrong_costs: String(-ofAnswer.least) }),
    ...(ofAnswer.least > 0 && {
      least: String(ofAnswer.least),
      most: String(ofAnswer.most),
    }),
  });
  const last = chosen.at(-1);
  return (
    <>
      <div ref={sumRef} className="staff-sum">
        <div ref={sum} role="status" tabIndex={-1}>
          <span>
            {ofTemplate.points(pointsIn(section, chosen), section.points)}
          </span>{" "}
          {lack === undefined ? (
            <span>{words.whole}</span>
          ) : chosen.length === 0 ? null : (
            <Highlight>{lackWords(lack)}</Highlight>
          )}
        </div>
        <ActionLink
          to={`/item-bank/templates/${template.id}`}
          variant="primary"
        >
          {words.done}
        </ActionLink>
      </div>
      {last === undefined ? (
        <p>{words.none}</p>
      ) : (
        <details className="staff-details" open={places !== undefined}>
          <summary>{words.chosen(chosen.length, last.title)}</summary>
          <ChosenList
            section={section}
            chosen={chosen}
            onChange={(moved) => change(() => moved)}
            onRemove={remove}
          />
        </details>
      )}
      <FreePlaces section={section} chosen={chosen} />
      <section className="staff-section">
        <div className="staff-head">
          <h2>{words.add}</h2>
          <div className="staff-actions">
            <ActionLink to={`/item-bank/questions/paste?${pasted.toString()}`}>
              {words.paste}
            </ActionLink>
          </div>
        </div>
        {places !== undefined && free === 0 ? (
          <p>{words.allTaken(places.length)}</p>
        ) : null}
        <div className="staff-actions" role="group" aria-label={words.from}>
          <Button isPressed={!isOfSets} onPress={() => setIsOfSets(false)}>
            {words.questions}
          </Button>
          <Button isPressed={isOfSets} onPress={() => setIsOfSets(true)}>
            {words.sets}
          </Button>
        </div>
        {isOfSets ? (
          <SetPicker
            taken={taken}
            saidOf={({ points }) =>
              points === undefined ? undefined : words.points(points)
            }
            barOf={barOf}
            onAdd={(set, { points = 0, question_set: { items } }) => {
              add([chosenOf(set, points, items.length)]);
              say(assembly.added(set.title));
            }}
          />
        ) : (
          <ItemPicker
            label={words.title(section.title)}
            taken={taken}
            takingOf={takingOf}
            {...(free === undefined ? {} : { mostTogether: free })}
            onAdd={(items) => {
              add(items.map((item) => chosenOf(item, item.points ?? 0)));
            }}
            onRemove={remove}
          />
        )}
      </section>
    </>
  );
}

/** The screen of the section `section` of the template `template`. */
export function SectionScreen({
  template: id,
  section: identifier,
}: {
  readonly template: string;
  readonly section: string;
}): ReactNode {
  const { templates, section: words } = newTestStrings.useStrings();
  const language = useLanguage();
  const factsOf = useFacts();
  const { value: template, refusal } = useLoaded<TestTemplate>(
    `/v1/test-templates/${encodeURIComponent(id)}`,
  );
  const section =
    template &&
    sectionsOf(template).find(
      ({ qti_identifier: named }) => named === identifier,
    );
  return template === undefined || section === undefined ? (
    <UnreadPage
      title={templates.title}
      parent={{ to: "/item-bank/templates", title: templates.title }}
      refusal={refusal ?? (template && NO_SECTION)}
    />
  ) : (
    <Page
      title={words.title(section.title)}
      parent={{
        to: `/item-bank/templates/${id}`,
        title: template.name[language],
      }}
      lead={<p>{factsOf(section, section.time_limit_seconds)}</p>}
    >
      <SectionOfTemplate template={template} section={section} />
    </Page>
  );
}
