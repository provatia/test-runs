/**
 * The screen of a section of a test template: what an author has chosen for
 * it, the points that gives beside those it asks for, and where others are
 * found (`specs/platform/staff-interface` "Filling a template").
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
  useStableCallback,
} from "../../../components/index.ts";
import { useDraft } from "../../../forms/drafts.tsx";
import { itemBankStrings } from "../../../locales/item-bank/strings.ts";
import { useKindNames } from "../../../lists/kind-names.ts";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import { newTestStrings } from "../../../locales/new-test/strings.ts";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import { ActionLink } from "../../../navigation/routing.tsx";
import { useToast } from "../../../toast.tsx";
import { ItemPicker, type Taking } from "../picking/item-picker.tsx";
import { SetPicker } from "../picking/set-picker.tsx";
import { useFacts, useKindNote, useLackWords } from "./facts.ts";
import {
  type Chosen,
  chosenFor,
  chosenOf,
  draftKeyOf,
  EMPTY,
  fill,
  type Filled,
  isSet,
  lackOf,
  placesTaken,
  pointsIn,
  sectionsOf,
} from "./filled.ts";
import { useRenewal } from "./renewal.ts";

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
  const { assembly } = itemBankStrings.useStrings();
  const { section: words, template } = newTestStrings.useStrings();
  const kindNote = useKindNote(section);
  return (
    <OrderedList<Chosen>
      label={assembly.itemsOf(section.title)}
      items={chosen}
      itemKey={({ id }) => id}
      itemName={({ title }) => title}
      moveUpLabel={order.moveUp}
      moveDownLabel={order.moveDown}
      movedText={order.movedTo}
      onMove={(from, to) => {
        const others = chosen.filter((_, index) => index !== from);
        const moved = chosen.slice(from, from + 1);
        onChange([...others.slice(0, to), ...moved, ...others.slice(to)]);
      }}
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
                    kindNote(each.kinds),
                  )
                )}
              </div>
            </div>
            <Button
              label={assembly.removeItem(each.title)}
              variant="text"
              onPress={() => {
                onRemove(each);
              }}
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
  const { assembly } = itemBankStrings.useStrings();
  const { section: words, template: ofTemplate } = newTestStrings.useStrings();
  const lackWords = useLackWords();
  const kindNote = useKindNote(section);
  const say = useToast();
  const [filled, setFilled] = useDraft<Filled>(draftKeyOf(template.id), EMPTY);
  useRenewal(filled, setFilled);
  const [isOfSets, setIsOfSets] = useState(false);
  const chosen = chosenFor(filled, section);
  const lack = lackOf(section, chosen);
  const { places } = section;
  const each = places?.[0]?.points;
  const free =
    places === undefined ? undefined : places.length - placesTaken(chosen);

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
    change((before) => [
      ...before,
      ...added.filter(({ id }) => before.every((held) => held.id !== id)),
    ]);
  };
  const remove = useStableCallback(
    ({ id, title }: Pick<Chosen, "id" | "title">) => {
      const at = chosen.findIndex((held) => held.id === id);
      const removed = chosen.slice(at, at + 1);
      isChanged.current = true;
      change((before) => before.filter((held) => held.id !== id));
      say(assembly.removed(title), () => {
        change((before) => [
          ...before.slice(0, at),
          ...removed,
          ...before.slice(at),
        ]);
      });
    },
  );

  /** The title of the section of each content object chosen, by identifier. */
  const usedIn = useMemo(
    () =>
      new Map(
        sectionsOf(template).flatMap((held) =>
          chosenFor(filled, held).map(({ id }) => [id, held] as const),
        ),
      ),
    [template, filled],
  );
  const takingOf = useCallback(
    ({ id, points, question_kinds: kinds }: ListedContent): Taking => {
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
      if (each !== undefined && points !== each) {
        return not(words.otherPoints(each));
      }
      return user === section
        ? {
            press: "remove",
            said: joined(given, words.isChosen, kindNote(kinds)),
          }
        : {
            press: free === 0 ? "none" : "add",
            said: joined(given, kindNote(kinds)),
          };
    },
    [usedIn, section, words, each, free, kindNote],
  );
  const barOf = (
    { title }: ListedContent,
    { points, question_set: { items, select } }: QuestionSetVersion,
  ) => {
    if (select !== undefined && select < items.length) {
      return words.someOfSet(title, select, items.length);
    }
    if (points === undefined) {
      return words.setWithoutPoints(title);
    }
    if (each !== undefined && points !== each * items.length) {
      return words.setOfOtherPoints(title, each);
    }
    return free !== undefined && items.length > free
      ? words.tooLongSet(title, items.length, free)
      : undefined;
  };

  // The page of pasted questions gives them back to the section it is told.
  const pasted = new URLSearchParams({
    template: template.id,
    section: section.qti_identifier,
    points: String(each ?? section.points / section.question_count),
    ...(section.wrong_costs > 0 && {
      wrong_costs: String(section.wrong_costs),
    }),
  });
  const last = chosen.at(-1);
  return (
    <>
      <div className="staff-sum">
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
            onChange={(moved) => {
              change(() => moved);
            }}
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
          {[false, true].map((ofSets) => (
            <Button
              key={String(ofSets)}
              isPressed={isOfSets === ofSets}
              onPress={() => {
                setIsOfSets(ofSets);
              }}
            >
              {ofSets ? words.sets : words.questions}
            </Button>
          ))}
        </div>
        {isOfSets ? (
          <SetPicker
            taken={new Set(usedIn.keys())}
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
