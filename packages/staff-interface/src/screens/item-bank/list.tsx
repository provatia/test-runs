/**
 * The item bank: a search first, then the questions, the passages, the
 * question sets, and the tests; writing a question and assembling a test; and,
 * seldom used, the import of a package and the export of some items together.
 */
import type {
  ContentKind,
  ListedContent,
  Scope,
} from "@provatia/platform-client";
import { type ReactNode, useCallback, useState } from "react";

import { type Pages, usePages } from "../../api/lists.ts";
import { RefusalNotice } from "../../api/refusal.tsx";
import { Button, Popover, Row } from "../../components/index.ts";
import { FileButton } from "../../forms/file-button.tsx";
import { focusHeading } from "../../heading.ts";
import {
  ChoiceBox,
  type Choices,
  useChoices,
  useChosen,
} from "../../lists/choices.tsx";
import {
  ANYTHING,
  contentPath,
  ContentSearch,
  isOfQuestions,
  type Sought,
} from "../../lists/content-search.tsx";
import { Listing } from "../../lists/listing.tsx";
import { QuestionNote } from "../../lists/question-note.tsx";
import { useLanguage, useStrings } from "../../locales/localization.tsx";
import { itemBankStrings } from "../../locales/part-strings.ts";
import { useKept } from "../../navigation/kept.ts";
import { Page } from "../../navigation/page.tsx";
import { ActionLink, Link } from "../../navigation/routing.tsx";
import { shownDay } from "../../time/shown.ts";

/** An item version, as an export names one. */
interface ChosenItem {
  readonly item: string;
  readonly version: number;
}

/** The content of the kind `kind` that `sought` names. */
function useContent(kind: ContentKind, sought: Sought): Pages<ListedContent> {
  return usePages<ListedContent>(
    kind !== "item" && isOfQuestions(sought)
      ? undefined
      : contentPath(kind, sought),
  );
}

/** What is done with the items chosen. */
function ChosenItems({
  choices,
  onEnd,
}: {
  readonly choices: Choices<ChosenItem>;
  readonly onEnd: () => void;
}): ReactNode {
  const strings = useStrings();
  const { itemBank: words } = itemBankStrings.useStrings();
  const chosen = useChosen(choices);
  return (
    <div className="staff-actions">
      <span role="status">{words.chosen(chosen.length)}</span>
      {chosen.length === 0 ? null : (
        <FileButton
          label={words.exportChosen}
          path="/v1/exports"
          body={{ items: chosen }}
          name="items.zip"
          rules={words.rules}
        />
      )}
      <Button variant="text" onPress={onEnd}>
        {strings.cancel}
      </Button>
    </div>
  );
}

/** How an organisation that has no content begins. */
function Beginning(): ReactNode {
  const { itemBank: words } = itemBankStrings.useStrings();
  return (
    <>
      <div className="staff-section">
        <p>{words.beginning}</p>
        <div>
          <ActionLink to="/item-bank/questions/new" variant="primary">
            {words.writeQuestion}
          </ActionLink>
        </div>
      </div>
      <section className="staff-section">
        <h2>{words.existing}</h2>
        <ul className="provatia-rows">
          <Row
            title={
              <Link to="/item-bank/questions/paste">
                {words.pasteQuestions}
              </Link>
            }
          >
            {words.pastePurpose}
          </Row>
          <Row
            title={<Link to="/item-bank/passages/new">{words.newPassage}</Link>}
          >
            {words.passagePurpose}
          </Row>
          <Row title={<Link to="/item-bank/import">{words.import}</Link>}>
            {words.importPurpose}
          </Row>
          <Row
            title={
              <Link to="/item-bank/templates">{words.testFromTemplate}</Link>
            }
          >
            {words.templatePurpose}
          </Row>
        </ul>
      </section>
    </>
  );
}

/** The screen of the list, for a staff member whose scopes are `scopes`. */
export function ItemBank({
  scopes,
}: {
  readonly scopes: readonly Scope[];
}): ReactNode {
  const strings = useStrings();
  const { questionSet, itemBank: words } = itemBankStrings.useStrings();
  const language = useLanguage();
  const [sought, setSought] = useKept("sought", ANYTHING);
  const [isChoosing, setIsChoosing] = useState(false);
  const choices = useChoices<ChosenItem>();
  const items = useContent("item", sought);
  const stimuli = useContent("stimulus", sought);
  const sections = useContent("section", sought);
  const tests = useContent("test", sought);
  const isNarrowed = isOfQuestions(sought);
  const lists = [
    { title: words.items, pages: items },
    ...(isNarrowed
      ? []
      : [
          { title: words.stimuli, pages: stimuli },
          { title: words.sections, pages: sections },
          { title: words.tests, pages: tests },
        ]),
  ];
  // A page without rows may have others before or after it: the one after the
  // last test may hold what a preview made, which is not listed.
  const isEmpty = ({ rows, hasOthers }: Pages<ListedContent>) =>
    rows?.length === 0 && !hasOthers;
  // What refuses one of the lists refuses them all, and is said once.
  const refusal = lists.find(({ pages }) => pages.refusal !== undefined)?.pages
    .refusal;
  const isNothing =
    refusal === undefined && lists.every(({ pages }) => isEmpty(pages));
  const isWriter = scopes.includes("content:write");
  // An organisation that has nothing is offered how to begin.
  const isNew = sought.title === "" && !isNarrowed && isNothing;
  const row = useCallback(
    (content: ListedContent) => {
      const { id, title, version, kind } = content;
      const versionNumber =
        version === 1 ? undefined : strings.content.versionNumber(version);
      return (
        <Row
          title={<Link to={`/item-bank/${id}`}>{title}</Link>}
          actions={
            isChoosing && kind === "item" ? (
              <ChoiceBox<ChosenItem>
                choices={choices}
                rowKey={id}
                value={{ item: id, version }}
                label={strings.content.chooseItem(title)}
              />
            ) : undefined
          }
        >
          {kind === "item" ? (
            <QuestionNote question={content}>{versionNumber}</QuestionNote>
          ) : (
            [shownDay(content.created_at, language), versionNumber]
              .filter(Boolean)
              .join(" \u00b7 ")
          )}
        </Row>
      );
    },
    [strings, language, isChoosing, choices],
  );
  return (
    <Page
      title={strings.areas.itemBank}
      actions={
        <>
          {items.rows?.length || (isWriter && !isNew) ? (
            <Popover look="text" label={strings.more}>
              {isWriter ? (
                <ActionLink to="/item-bank/questions/paste" variant="text">
                  {words.pasteQuestions}
                </ActionLink>
              ) : null}
              {isWriter ? (
                <ActionLink to="/item-bank/passages/new" variant="text">
                  {words.newPassage}
                </ActionLink>
              ) : null}
              {isWriter && items.rows?.length ? (
                <ActionLink to="/item-bank/question-sets/new" variant="text">
                  {questionSet.make}
                </ActionLink>
              ) : null}
              {isWriter ? (
                <ActionLink to="/item-bank/import" variant="text">
                  {words.import}
                </ActionLink>
              ) : null}
              {items.rows?.length ? (
                <Button variant="text" onPress={() => setIsChoosing(true)}>
                  {words.exportSome}
                </Button>
              ) : null}
            </Popover>
          ) : null}
          {isWriter && !isNew ? (
            <>
              <ActionLink to="/item-bank/new-test">{words.newTest}</ActionLink>
              <ActionLink to="/item-bank/questions/new" variant="primary">
                {words.newQuestion}
              </ActionLink>
            </>
          ) : null}
        </>
      }
    >
      <div className="staff-section">
        {isNew ? null : <ContentSearch sought={sought} onSearch={setSought} />}
        {isChoosing ? (
          <ChosenItems
            choices={choices}
            onEnd={() => {
              choices.clear();
              setIsChoosing(false);
              focusHeading();
            }}
          />
        ) : null}
      </div>
      <RefusalNotice refusal={refusal} />
      {isNew ? (
        isWriter ? (
          <Beginning />
        ) : (
          <p>{strings.content.empty}</p>
        )
      ) : isNothing ? (
        <p>{isNarrowed ? strings.content.noneFound : words.noMatch}</p>
      ) : (
        lists.map(({ title, pages }) =>
          pages.rows === undefined || isEmpty(pages) ? null : (
            <section key={title} className="staff-section">
              {/* The heading of the page is that of its questions. */}
              {pages === items ? null : <h2>{title}</h2>}
              <Listing
                label={title}
                pages={{ ...pages, refusal: undefined }}
                rowKey={({ id }) => id}
                emptyText=""
              >
                {row}
              </Listing>
            </section>
          ),
        )
      )}
    </Page>
  );
}
