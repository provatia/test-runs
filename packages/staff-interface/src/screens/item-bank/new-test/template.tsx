/**
 * The test of a template: what its parts, times, points, and scores are,
 * which an author reads before they begin, and what is chosen and what is
 * missing of each section, until the test is created
 * (`specs/platform/staff-interface/tests` "Filling a template").
 */
import type {
  TemplateSection,
  Test,
  TestTemplate,
} from "@provatia/platform-client";
import { type ReactNode, useMemo, useState } from "react";

import { useLoaded } from "../../../api/loading.ts";
import { useOperation } from "../../../api/operation.ts";
import { type Refusal, RefusalNotice } from "../../../api/refusal.tsx";
import {
  Button,
  Highlight,
  Notice,
  Row,
  Rows,
  TextField,
} from "../../../components/index.ts";
import { useSavedDraft } from "../../../forms/drafts.tsx";
import { useRefusalFocus } from "../../../forms/form.tsx";
import { focusHeading } from "../../../heading.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import {
  itemBankStrings,
  newTestStrings,
} from "../../../locales/part-strings.ts";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import { ActionLink, Link, useNavigate } from "../../../navigation/routing.tsx";
import { shownDuration } from "../../../time/shown.ts";
import { useToast } from "../../../toast.tsx";
import { useMustGive } from "../answer-points.ts";
import { refusedPointers } from "../assembly/refused.ts";
import { useFacts, useLackWords } from "./facts.ts";
import {
  chosenFor,
  draftKeyOf,
  EMPTY,
  type Filled,
  isPage,
  isSet,
  hasUnknown,
  lackOf,
  orEmpty,
  pointsIn,
  sectionsOf,
} from "./filled.ts";
import "./new-test.css";
import { useRenewal } from "./renewal.ts";

/** A test part of a template. */
type Part = TestTemplate["parts"][number];

/** The part of an estimated score's label that says that it is one. */
const SAYS_ESTIMATED = /, perkiraan simulasi \(simulation estimate\)$/;

/** What is to be known of the test of `template` as a whole. */
function TestFacts({
  template,
}: {
  readonly template: TestTemplate;
}): ReactNode {
  const { template: words } = newTestStrings.useStrings();
  const language = useLanguage();
  const { parts, time_limit_seconds: limit, estimated_scores } = template;
  const ofOne = parts.length === 1 ? parts[0]?.time_limit_seconds : undefined;
  return (
    <dl className="staff-facts">
      <dt>{words.time}</dt>
      <dd>
        {limit !== undefined
          ? words.timeForAll(shownDuration(limit, language))
          : ofOne !== undefined
            ? shownDuration(ofOne, language)
            : words.timeInParts(
                parts.filter(({ sections }) => !sections.every(isPage)).length,
              )}
      </dd>
      {estimated_scores.length === 0 ? null : (
        <>
          <dt>{words.estimatedScores}</dt>
          <dd>
            <p>
              {estimated_scores
                .map((label) => label.replace(SAYS_ESTIMATED, ""))
                .join(", ")}
            </p>
            <p className="provatia-field-description">{words.whyEstimated}</p>
          </dd>
        </>
      )}
    </dl>
  );
}

/** A section as the screen shows it. */
interface ShownSection {
  readonly section: TemplateSection;
  /** What it is called here: as its test part where that has no other. */
  readonly name: string;
  readonly time: number | undefined;
}

/** Sections that stand in one list: of one test part, or of several. */
interface Group {
  /** The number of its first test part. */
  readonly number: number;
  readonly heading: string;
  /** The seconds for all of it, where that is one test part. */
  readonly time: number | undefined;
  readonly sections: readonly ShownSection[];
}

/**
 * The sections of `template` in lists: those of test parts of one section
 * that follow one another together, and each other test part by itself.
 */
function useGroups({ parts }: TestTemplate): readonly Group[] {
  const { itemBank } = itemBankStrings.useStrings();
  const { template: words } = newTestStrings.useStrings();
  const runs: { readonly number: number; readonly parts: readonly Part[] }[] =
    [];
  for (const [index, part] of parts.entries()) {
    const last = runs.at(-1);
    if (
      last?.parts.at(-1)?.sections.length === 1 &&
      part.sections.length === 1
    ) {
      runs.splice(-1, 1, { ...last, parts: [...last.parts, part] });
    } else {
      runs.push({ number: index + 1, parts: [part] });
    }
  }
  return runs.map(({ number, parts: run }) => {
    const [first, ...others] = run;
    const isOne = first !== undefined && others.length === 0;
    return {
      number,
      heading: isOne
        ? itemBank.partHeading(number, first.title)
        : words.partsHeading(number, number + others.length),
      time: isOne ? first.time_limit_seconds : undefined,
      sections: run.flatMap((part, index) =>
        part.sections.map((section) => ({
          section,
          name: isOne
            ? section.title
            : itemBank.partHeading(number + index, part.title),
          time: isOne ? section.time_limit_seconds : part.time_limit_seconds,
        })),
      ),
    };
  });
}

/** The groups `groups`, each section a row with what is chosen for it. */
function Sections({
  template,
  groups,
  filled,
  refusedOf,
}: {
  readonly template: TestTemplate;
  readonly groups: readonly Group[];
  readonly filled: Filled;
  /** Why `section` is refused, if it is. */
  readonly refusedOf: (section: TemplateSection) => string | undefined;
}): ReactNode {
  const { template: words } = newTestStrings.useStrings();
  const language = useLanguage();
  const factsOf = useFacts();
  const lackWords = useLackWords();
  return groups.map(({ number, heading, time: ofAll, sections }) => {
    const isAlone = groups.length === 1;
    const rows = (
      <Rows
        key={number}
        label={isAlone ? words.contents : heading}
        rows={sections}
        rowKey={({ section }) => section.qti_identifier}
      >
        {({ section, name, time }) => {
          if (isPage(section)) {
            return <Row title={name}>{words.instructions}</Row>;
          }
          const chosen = chosenFor(filled, section);
          const lack = lackOf(section, chosen);
          const isBegun = chosen.length > 0;
          const refused = refusedOf(section);
          return (
            <Row
              title={name}
              value={words.points(pointsIn(section, chosen), section.points)}
              actions={
                <ActionLink
                  to={`/item-bank/templates/${template.id}/sections/${section.qti_identifier}`}
                  label={(isBegun ? words.changeFor : words.chooseFor)(name)}
                >
                  {isBegun ? words.change : words.choose}
                </ActionLink>
              }
            >
              <div>{factsOf(section, time)}</div>
              {refused !== undefined ? (
                <p
                  className="provatia-field-error"
                  data-refused=""
                  tabIndex={-1}
                >
                  {refused}
                </p>
              ) : isBegun && lack !== undefined ? (
                <Highlight>{lackWords(lack)}</Highlight>
              ) : null}
            </Row>
          );
        }}
      </Rows>
    );
    return isAlone ? (
      rows
    ) : (
      <section key={number} className="staff-section">
        <h3>{heading}</h3>
        {ofAll === undefined ? null : (
          <p className="staff-lead">{shownDuration(ofAll, language)}</p>
        )}
        {rows}
      </section>
    );
  });
}

/** How the test of `template` is saved. */
function savingOf(template: TestTemplate) {
  return {
    requestOf: (filled: Filled) => ({
      path: `/v1/test-templates/${template.id}/tests`,
      body: {
        title: filled.title.trim(),
        sections: sectionsOf(template).map((section) => ({
          qti_identifier: section.qti_identifier,
          questions: chosenFor(filled, section).map((chosen) =>
            isSet(chosen) ? { question_set: chosen.id } : { item: chosen.id },
          ),
        })),
      },
    }),
    // A test that stands is changed on its own page.
    asChangeOf: () => undefined,
  };
}

/** How many of the sections that lack something are named. */
const NAMED = 3;

/** `label`, and the first of `names` after it. */
function named(
  label: string,
  names: readonly string[],
  more: (count: number) => string,
): string {
  const first = names.length > NAMED + 1 ? names.slice(0, NAMED) : names;
  const rest = names.length - first.length;
  return `${label}: ${[...first, ...(rest > 0 ? [more(rest)] : [])].join(" \u00b7 ")}`;
}

/** What is missing of the test, and too many. */
function Missing({
  filled,
  groups,
}: {
  readonly filled: Filled;
  readonly groups: readonly Group[];
}): ReactNode {
  const { template: words } = newTestStrings.useStrings();
  const lacks = groups.flatMap(({ sections }) =>
    sections.map(({ section, name }) => {
      const chosen = chosenFor(filled, section);
      return {
        name,
        of: lackOf(section, chosen)?.of,
        isUnknown: hasUnknown(chosen),
      };
    }),
  );
  const namesOf = (isNamed: (lack: (typeof lacks)[number]) => boolean) =>
    lacks.filter(isNamed).map(({ name }) => name);
  const tooMany = namesOf(({ of }) => of === "tooManyPoints");
  const others = namesOf(({ of }) => of === "otherScoring");
  const unknown = namesOf(({ isUnknown }) => isUnknown);
  const missing = [
    ...(filled.title.trim() === "" ? [words.theTitle] : []),
    ...namesOf(
      ({ of }) =>
        of !== undefined && of !== "tooManyPoints" && of !== "otherScoring",
    ),
  ];
  return (
    <div role="status">
      {missing.length === 0 ? null : (
        <p>{named(words.missing, missing, words.more)}</p>
      )}
      {tooMany.length === 0 ? null : (
        <p>{named(words.tooMany, tooMany, words.more)}</p>
      )}
      {others.length === 0 ? null : (
        <p>{named(words.otherScoring, others, words.more)}</p>
      )}
      {missing.length + tooMany.length + others.length > 0 ? null : (
        <p>{words.whole}</p>
      )}
      {unknown.length === 0 ? null : (
        <p>{named(words.unknownScoring, unknown, words.more)}</p>
      )}
    </div>
  );
}

/**
 * Why each section is refused by the platform, by its QTI identifier, `sent`
 * being what `refusal` refuses: a pointer names a section by its place, and a
 * question by its place in it.
 */
function useRefused(
  template: TestTemplate,
  refusal: Refusal | undefined,
  sent: Filled | undefined,
): ReadonlyMap<string, string> {
  const { template: words } = newTestStrings.useStrings();
  const sections = sectionsOf(template);
  const refused = new Map<string, string>();
  for (const pointer of refusedPointers(refusal)) {
    const [, at = "", question = ""] =
      /^\/sections\/(\d+)\/questions(?:\/(\d+))?/.exec(pointer) ?? [];
    const section = at === "" ? undefined : sections[Number(at)];
    if (section !== undefined) {
      const chosen =
        question === ""
          ? undefined
          : sent && chosenFor(sent, section)[Number(question)];
      refused.set(
        section.qti_identifier,
        chosen === undefined
          ? words.asks(section.points)
          : words.refused(chosen.title),
      );
    }
  }
  return refused;
}

/** The test of `template`. */
function TestOfTemplate({
  template,
}: {
  readonly template: TestTemplate;
}): ReactNode {
  const { assembly, questionSet } = itemBankStrings.useStrings();
  const { template: words } = newTestStrings.useStrings();
  const lackWords = useLackWords();
  const mustGive = useMustGive();
  const say = useToast();
  const navigate = useNavigate();
  const creating = useOperation();
  const { refusal } = creating;
  const {
    draft: filled,
    setDraft: setFilled,
    isSaving,
    save,
  } = useSavedDraft<Filled, Test>(
    draftKeyOf(template.id),
    EMPTY,
    creating,
    useMemo(() => savingOf(template), [template]),
  );
  // What was refused may have been changed by a colleague.
  useRenewal(filled, setFilled, refusal);
  const [sent, setSent] = useState<Filled>();
  /** That a press found something missing: another object for each. */
  const [fault, setFault] = useState<object>();
  const fields = useRefusalFocus<HTMLDivElement>(fault ?? refusal);
  const groups = useGroups(template);
  const refused = useRefused(template, refusal, sent);
  const refusedOf = (section: TemplateSection): string | undefined => {
    const lack = lackOf(section, chosenFor(filled, section));
    return fault !== undefined && lack !== undefined
      ? lack.of === "tooManyPoints" || lack.of === "points"
        ? `${lackWords(lack)} \u00b7 ${words.asks(section.points)}`
        : lack.of === "otherScoring"
          ? `${lackWords(lack)} \u00b7 ${mustGive([section.answer_points])}`
          : lackWords(lack)
      : refused.get(section.qti_identifier);
  };
  const isUntitled = filled.title.trim() === "";
  const isTitleRefused =
    (fault !== undefined && isUntitled) ||
    (refusedPointers(refusal).includes("/title") &&
      filled.title === sent?.title);
  const count = sectionsOf(template).reduce(
    (all, { question_count: each }) => all + each,
    0,
  );
  const create = () => {
    if (
      isUntitled ||
      sectionsOf(template).some(
        (section) => lackOf(section, chosenFor(filled, section)) !== undefined,
      )
    ) {
      creating.refuse();
      setFault({});
      return;
    }
    setFault(undefined);
    setSent(filled);
    save(({ id }, _, isEarlier) => {
      say(isEarlier ? words.createdBefore : words.created);
      navigate(`/item-bank/${id}`);
    });
  };
  return (
    <div ref={fields} className="staff-template">
      <div className="staff-template" inert={isSaving}>
        <div className="staff-form">
          <TextField
            label={words.title}
            description={words.titleDescription}
            name="title"
            autoComplete="off"
            isRequired
            value={filled.title}
            onChange={(title) => {
              setFilled((before) => orEmpty({ ...before, title }));
            }}
            {...(isTitleRefused && { errorMessage: words.titleRule })}
          />
        </div>
        <TestFacts template={template} />
        <section className="staff-section">
          <h2>{words.contents}</h2>
          <p className="staff-lead">{words.count(count)}</p>
          <Sections
            template={template}
            groups={groups}
            filled={filled}
            refusedOf={refusedOf}
          />
        </section>
      </div>
      <div className="staff-section">
        <Missing filled={filled} groups={groups} />
        <RefusalNotice
          refusal={refusal}
          rules={Object.fromEntries(
            refusedPointers(refusal)
              .filter(
                (pointer) =>
                  pointer === "/title" || pointer.startsWith("/sections/"),
              )
              .map((pointer) => [pointer, ""]),
          )}
        />
        {isSaving ? <Notice>{assembly.sending}</Notice> : null}
        <div className="staff-actions">
          <Button variant="primary" onPress={create}>
            {words.create}
          </Button>
          {filled === EMPTY || isSaving ? null : (
            <Button
              variant="text"
              onPress={() => {
                setFilled(EMPTY);
                setFault(undefined);
                creating.refuse();
                say(words.discarded, () => setFilled(filled));
                focusHeading();
              }}
            >
              {words.startOver}
            </Button>
          )}
        </div>
        {filled === EMPTY ? null : (
          <p className="provatia-field-description">
            <span>{words.kept}</span>{" "}
            <Link to="/item-bank/question-sets/new">{questionSet.make}</Link>
          </p>
        )}
      </div>
    </div>
  );
}

/** The screen of the template `id`. */
export function Template({ id }: { readonly id: string }): ReactNode {
  const { templates: words } = newTestStrings.useStrings();
  const language = useLanguage();
  const { value: template, refusal } = useLoaded<TestTemplate>(
    `/v1/test-templates/${encodeURIComponent(id)}`,
  );
  const parent = { to: "/item-bank/templates", title: words.title };
  return template === undefined ? (
    <UnreadPage title={words.title} parent={parent} refusal={refusal} />
  ) : (
    <Page
      title={template.name[language]}
      parent={parent}
      lead={<p>{template.description[language]}</p>}
    >
      <TestOfTemplate template={template} />
    </Page>
  );
}
