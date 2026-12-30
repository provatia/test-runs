/**
 * The screen of a content object, as of its latest version or of another:
 * what the version declares, its QTI document, its preview and its export,
 * and the deletion of the content object with every version of it.
 */
import type {
  AssembledTest,
  ContentDescription,
  ListedContent,
  QuestionSetVersion,
  QuestionsOfTest,
  Scope,
  StoredPassage,
  StoredQuestion,
  Test,
} from "@provatia/platform-client";
import { Fragment, type ReactNode, useState } from "react";

import { type Changing, useChanging, useLoaded } from "../../api/loading.ts";
import { useOperation } from "../../api/operation.ts";
import { RefusalNotice } from "../../api/refusal.tsx";
import { Notice, Popover } from "../../components/index.ts";
import { ConfirmedButton } from "../../forms/confirmed-button.tsx";
import { FileButton } from "../../forms/file-button.tsx";
import { QuestionNote } from "../../lists/question-note.tsx";
import { useLanguage, useStrings } from "../../locales/localization.tsx";
import { itemBankStrings } from "../../locales/part-strings.ts";
import { Page, UnreadPage } from "../../navigation/page.tsx";
import { part, Parts } from "../../navigation/parts.tsx";
import { ActionLink, Link, useQuery } from "../../navigation/routing.tsx";
import { shownDay } from "../../time/shown.ts";
import { EachNeeds } from "../examinations/needs.tsx";
import { offeredPath } from "../examinations/offered.ts";
import {
  Faults,
  KeyRemedy,
  NotRun,
  Scores,
  UnreachedEntries,
} from "./description.tsx";
import { useDeletion } from "./deletion.ts";
import { contentsOf, useListed } from "./listed.ts";
import { QuestionSetShown } from "./question-set-shown.tsx";
import { NotChangedHere } from "./question/not-changed.tsx";
import { References } from "./references.tsx";
import { partTitle } from "./sections.ts";
import { Structure } from "./structure.tsx";
import { TopicForm } from "./topic.tsx";
import { WhereUsed } from "./used.tsx";

/** A question, which the player's item renderer shows. */
const QuestionShown = part(
  async () => (await import("./question/shown.tsx")).QuestionShown,
);

/** The text of a passage. */
const PassageShown = part(
  async () => (await import("./question/shown.tsx")).PassageShown,
);

/**
 * The QTI document of the version at `path`, read once it is opened, with the
 * identifier `identifier` it has.
 */
function QtiDocument({
  path,
  identifier,
}: {
  readonly path: string;
  readonly identifier: string;
}): ReactNode {
  const { itemBank: words } = itemBankStrings.useStrings();
  const [document, setDocument] = useState<string>();
  const reading = useOperation();
  const read = async () => {
    const file = await reading.sendForFile("GET", path);
    if (file?.ok === true) {
      setDocument(await file.value.text());
    }
  };
  return (
    <details
      className="staff-details"
      onToggle={(event) => {
        if (event.currentTarget.open && document === undefined) {
          // The operation shows a refusal, and neither it nor the text of a
          // file read whole rejects.
          void read();
        }
      }}
    >
      <summary>{words.documentHeading}</summary>
      <dl className="staff-facts">
        <dt>{words.qtiIdentifier}</dt>
        <dd>
          <code>{identifier}</code>
        </dd>
      </dl>
      <RefusalNotice refusal={reading.refusal} />
      {document === undefined ? null : (
        <pre className="staff-document">{document}</pre>
      )}
    </details>
  );
}

/** A section of a test, with the titles of the items it holds. */
interface OutlinedSection {
  readonly title: string;
  /** The question set that stands in the place of the section, if one does. */
  readonly questionSet?: string;
  readonly items: readonly Pick<ListedContent, "id" | "title">[];
}

/** The items of `parts`, the test parts of the test `title`, by its sections. */
function Outline({
  title,
  parts,
}: {
  readonly title: string;
  readonly parts: readonly {
    readonly title?: string | undefined;
    readonly sections: readonly OutlinedSection[];
  }[];
}): ReactNode {
  const { itemBank: words } = itemBankStrings.useStrings();
  const isOne = parts.length === 1 && parts[0]?.sections.length === 1;
  return parts.map((part, index) => {
    const ofPart = partTitle(part, parts);
    const Heading = ofPart === undefined ? "h2" : "h3";
    const sections = part.sections.map((section, place) => (
      <section key={place} className="staff-section">
        <Heading>
          {section.questionSet !== undefined ? (
            <Link to={`/item-bank/${section.questionSet}`}>
              {section.title}
            </Link>
          ) : isOne && section.title === title ? (
            words.items
          ) : (
            section.title
          )}
        </Heading>
        {section.items.length === 0 ? null : (
          <ol className="staff-outline">
            {section.items.map((item, number) => (
              <li key={number}>
                <Link to={`/item-bank/${item.id}`}>{item.title}</Link>
              </li>
            ))}
          </ol>
        )}
      </section>
    ));
    return ofPart === undefined ? (
      <Fragment key={index}>{sections}</Fragment>
    ) : (
      <section key={index} className="staff-section">
        <h2>{ofPart}</h2>
        {sections}
      </section>
    );
  });
}

/** The items of the test `test`, which the assessment platform assembled. */
function AssemblyOutline({
  test,
}: {
  readonly test: AssembledTest;
}): ReactNode {
  const { value: contents, refusal } = useListed(contentsOf(test.assembly));
  if (contents === undefined) {
    return <RefusalNotice refusal={refusal} />;
  }
  const titled = (id: string) => ({ id, title: contents.get(id)?.title ?? id });
  return (
    <Outline
      title={test.assembly.title}
      parts={test.assembly.parts.map((part) => ({
        title: part.title,
        sections: part.sections.map((section) =>
          "question_set" in section
            ? {
                title: titled(section.question_set).title,
                questionSet: section.question_set,
                items: [],
              }
            : {
                title: section.title,
                items: section.items.map(({ item }) => titled(item)),
              },
        ),
      }))}
    />
  );
}

/** What version `version` of the test `id` needs of each candidate, if any. */
function NeedsOfTest({
  id,
  version,
}: {
  readonly id: string;
  readonly version: number;
}): ReactNode {
  const { value } = useLoaded<Test>(offeredPath(id, version), {
    isAside: true,
  });
  const needs = value?.candidate_needs;
  // The words are those of examinations, which most tests load none of.
  return needs === undefined ||
    needs.scores.length + needs.parts.length === 0 ? null : (
    <EachNeeds needs={needs} />
  );
}

/** The screen of version `version` of `content`. */
function VersionScreen({
  content,
  changing,
  version,
  scopes,
}: {
  readonly content: ListedContent;
  /** What a change of its topic is made on. */
  readonly changing: Changing<ListedContent>;
  readonly version: number;
  readonly scopes: readonly Scope[];
}): ReactNode {
  const strings = useStrings();
  const {
    itemBank: words,
    contentPage: page,
    assembly: assemblyWords,
    questionSet: setWords,
    exchange: exchangeWords,
  } = itemBankStrings.useStrings();
  const language = useLanguage();
  const path = `/v1/content/${content.id}/versions/${String(version)}`;
  const description = useLoaded<ContentDescription>(`${path}/description`);
  // A test that was imported has no assembly.
  const assembly = useLoaded<AssembledTest>(
    content.kind === "test" ? `/v1/tests/${content.id}/assembly` : undefined,
    { isAside: true },
  );
  const isLatest = version === content.version;
  const held = useLoaded<QuestionsOfTest>(
    isLatest && assembly.refusal?.problem?.code === "test_not_assembled"
      ? `/v1/tests/${content.id}/questions`
      : undefined,
    { isAside: true },
  );
  const isQuestion = content.kind === "item";
  const isPassage = content.kind === "stimulus";
  // One that is not written here is told by its refusal, below.
  const stored = useLoaded<StoredQuestion | StoredPassage>(
    isQuestion || isPassage
      ? `/v1/${isQuestion ? "questions" : "passages"}/${content.id}?version=${String(version)}`
      : undefined,
    { isAside: true },
  );
  // A section that a package brought is no question set.
  const set = useLoaded<QuestionSetVersion>(
    content.kind === "section"
      ? `/v1/question-sets/${content.id}?version=${String(version)}`
      : undefined,
    { isAside: true },
  );
  // The kernel holds a version of which the platform kept no record.
  const isCutOff = set.refusal?.problem?.code === "not_found";
  const changed = Number(useQuery().get("changed"));
  const deletion = useDeletion(content);
  const parent = { to: "/item-bank", title: strings.areas.itemBank };
  if (
    description.value === undefined ||
    ((isQuestion || isPassage) &&
      stored.value === undefined &&
      stored.refusal === undefined)
  ) {
    return (
      <UnreadPage
        title={content.title}
        parent={parent}
        refusal={description.refusal}
      />
    );
  }
  // The API gives the day of its first version alone.
  const since = `${strings.content.versionNumber(version)} \u00b7 ${page.created(shownDay(content.created_at, language, false))}`;
  const obstacles = stored.refusal?.problem;
  const isWrittenHere = stored.value !== undefined;
  const isTaken = content.kind === "item" || content.kind === "test";
  const isRun = description.value.vendor_extensions.length === 0;
  const referencedBy = deletion.refusal?.problem?.referenced_by;
  return (
    <Page
      title={description.value.title}
      parent={parent}
      lead={
        <p>
          <QuestionNote
            lead={isQuestion ? undefined : words.kinds[content.kind]}
            question={{
              ...content,
              question_kinds: description.value.question_kinds,
            }}
          >
            {since}
          </QuestionNote>
        </p>
      }
      actions={
        <>
          <Popover look="text" label={strings.more}>
            {isQuestion && isWrittenHere && isLatest ? (
              <ActionLink
                to={`/item-bank/questions/new?like=${content.id}`}
                variant="text"
              >
                {page.makeLike}
              </ActionLink>
            ) : null}
            {isTaken ? (
              <FileButton
                label={words.export}
                variant="text"
                path="/v1/exports"
                body={
                  content.kind === "test"
                    ? { test: content.id, test_version: version }
                    : { items: [{ item: content.id, version }] }
                }
                name={`${content.qti_identifier}-${String(version)}.zip`}
              />
            ) : null}
            <ConfirmedButton
              label={words.delete}
              variant="text"
              confirmation={{
                title: words.deleteTitle(content.title),
                consequences: words.deleteConsequences(content.version),
              }}
              onConfirm={deletion.remove}
            />
          </Popover>
          {isLatest &&
          (assembly.value !== undefined ||
            set.value !== undefined ||
            isCutOff) ? (
            <ActionLink to={`/item-bank/${content.id}/revision`}>
              {assemblyWords.revise}
            </ActionLink>
          ) : null}
          {held.value !== undefined ? (
            <ActionLink to={`/item-bank/${content.id}/revision`}>
              {exchangeWords.offer}
            </ActionLink>
          ) : null}
          {isWrittenHere && isLatest ? (
            <ActionLink to={`/item-bank/${content.id}/revision`}>
              {isPassage ? page.changePassage : page.change}
            </ActionLink>
          ) : null}
          {isPassage && isLatest ? (
            <>
              <ActionLink
                to={`/item-bank/questions/paste?passage=${content.id}`}
              >
                {words.pasteQuestions}
              </ActionLink>
              <ActionLink
                to={`/item-bank/questions/new?passage=${content.id}`}
                variant="primary"
              >
                {page.addQuestion}
              </ActionLink>
            </>
          ) : null}
          {content.kind === "test" &&
          isLatest &&
          isRun &&
          scopes.includes("examinations:write") ? (
            <ActionLink to={`/examinations/new?test=${content.id}`}>
              {words.useInExamination}
            </ActionLink>
          ) : null}
          {isTaken && isRun ? (
            <ActionLink
              to={`/item-bank/${content.id}/versions/${String(version)}/preview`}
              variant="primary"
            >
              {words.preview}
            </ActionLink>
          ) : null}
        </>
      }
    >
      <RefusalNotice refusal={deletion.refusal} />
      {deletion.preview === undefined ? null : (
        <Notice tone={deletion.preview === "ending" ? "info" : "error"}>
          {deletion.preview === "ending"
            ? words.deletedAfterPreview
            : words.keptByPreview}
        </Notice>
      )}
      <NotRun extensions={description.value.vendor_extensions} />
      <UnreachedEntries outcomes={description.value.outcomes} />
      {held.refusal?.problem?.code === "questions_not_exchangeable" ? (
        <Notice>{exchangeWords.refusals.questions_not_exchangeable}</Notice>
      ) : (
        <RefusalNotice refusal={held.refusal} />
      )}
      {referencedBy === undefined ? null : (
        <References
          content={content.id}
          referencedBy={referencedBy}
          scopes={scopes}
        />
      )}
      {isLatest && changed > 0 && version > changed + 1 ? (
        <Notice>
          <p>
            {page.savedMeanwhile(version, version - 1)}{" "}
            <Link
              to={`/item-bank/${content.id}/versions/${String(version - 1)}`}
            >
              {strings.content.versionNumber(version - 1)}
            </Link>
          </p>
        </Notice>
      ) : null}
      {version < content.version ? (
        <p>
          {words.laterVersion}{" "}
          <Link to={`/item-bank/${content.id}`}>
            {strings.content.versionNumber(content.version)}
          </Link>
        </p>
      ) : null}
      {isWrittenHere ? (
        <Faults description={description.value}>
          {isLatest ? <KeyRemedy description={description.value} /> : null}
        </Faults>
      ) : null}
      {stored.value !== undefined ? (
        <Parts>
          {"question" in stored.value ? (
            <QuestionShown stored={stored.value} />
          ) : (
            <PassageShown stored={stored.value} />
          )}
        </Parts>
      ) : obstacles?.code === "question_not_editable" ? (
        <NotChangedHere problem={obstacles} description={description.value} />
      ) : (
        <RefusalNotice refusal={stored.refusal} />
      )}
      {assembly.refusal?.problem?.code === "test_not_assembled" ? (
        <NeedsOfTest id={content.id} version={version} />
      ) : null}
      {description.value.structure === undefined ? null : (
        <Structure structure={description.value.structure} />
      )}
      {assembly.value?.version === version ? (
        <AssemblyOutline test={assembly.value} />
      ) : null}
      {held.value === undefined ? null : (
        <Outline
          title={description.value.title}
          parts={held.value.parts.map(({ title, sections }) => ({
            title,
            sections: sections.map((section) => ({
              title: section.title,
              items: section.questions.map((question) => ({
                id: question.item,
                title: question.title,
              })),
            })),
          }))}
        />
      )}
      {set.value !== undefined ? (
        <QuestionSetShown stored={set.value} />
      ) : isCutOff ? (
        <Notice>{setWords.isCutOff}</Notice>
      ) : set.refusal?.problem?.code === "not_a_question_set" ? null : (
        <RefusalNotice refusal={set.refusal} />
      )}
      {(isQuestion || isPassage || set.value !== undefined) && isLatest ? (
        <WhereUsed content={content} scopes={scopes} />
      ) : null}
      {isQuestion && isLatest ? (
        <TopicForm question={content} {...changing} />
      ) : null}
      <div className="staff-section">
        {content.version === 1 ? null : (
          <details className="staff-details">
            <summary>{words.versions}</summary>
            <ul className="staff-versions">
              {Array.from({ length: content.version }, (_, index) => {
                const number = content.version - index;
                return (
                  <li key={number}>
                    <Link
                      to={`/item-bank/${content.id}/versions/${String(number)}`}
                      isCurrent={number === version}
                    >
                      {index === 0
                        ? strings.content.latestVersion(number)
                        : String(number)}
                    </Link>
                  </li>
                );
              })}
            </ul>
          </details>
        )}
        <Scores outcomes={description.value.outcomes} />
        <QtiDocument path={path} identifier={content.qti_identifier} />
      </div>
    </Page>
  );
}

/**
 * The screen of the content object `id`, as of `version` or of its latest,
 * for a staff member whose scopes are `scopes`.
 */
export function ContentScreen({
  id,
  version,
  scopes,
}: {
  readonly id: string;
  readonly version?: number;
  readonly scopes: readonly Scope[];
}): ReactNode {
  const strings = useStrings();
  const loaded = useLoaded<ListedContent>(`/v1/content/${id}`);
  const changing = useChanging(loaded);
  const parent = { to: "/item-bank", title: strings.areas.itemBank };
  return changing.value === undefined ? (
    <UnreadPage title={parent.title} parent={parent} refusal={loaded.refusal} />
  ) : (
    <VersionScreen
      content={changing.value}
      changing={changing}
      version={version ?? changing.value.version}
      scopes={scopes}
    />
  );
}
