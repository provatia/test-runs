/**
 * The page of pasted questions: what was read of them is shown before any is
 * saved.
 */
import "../question.css";
import { directionOf } from "@provatia/player-components/direction";
import {
  type ReactNode,
  type SyntheticEvent,
  useDeferredValue,
  useEffect,
  useMemo,
  useState,
} from "react";

import { RefusalNotice } from "../../../../api/refusal.tsx";
import {
  CopyField,
  Notice,
  Row,
  Table,
  TextField,
} from "../../../../components/index.ts";
import { useDrafts } from "../../../../forms/draft-store.tsx";
import { Restorable, useDraft } from "../../../../forms/drafts.tsx";
import { useRefusalFocus } from "../../../../forms/form.tsx";
import { focusHeading } from "../../../../heading.ts";
import { writtenDecimal } from "../../../../language/entered-number.ts";
import { useStrings } from "../../../../locales/localization.tsx";
import {
  itemBankStrings,
  newTestStrings,
  questionStrings,
  textEditorStrings,
} from "../../../../locales/part-strings.ts";
import { Page, type Parent, UnreadPage } from "../../../../navigation/page.tsx";
import { ActionLink, Link, useQuery } from "../../../../navigation/routing.tsx";
import { areAlike, useMustGive } from "../../answer-points.ts";
import type { Chosen } from "../../new-test/filled.ts";
import { useNamedSection } from "../../new-test/named-section.ts";
import { isTooLong, TopicField } from "../../topic.tsx";
import { LanguageField, useFirstLanguage } from "../language-field.tsx";
import { isPoints, pointsOf } from "../answers/asked.ts";
import { FilesOf, useStoring } from "../files.tsx";
import { useNamedPassage } from "../named-passage.ts";
import { pastedFrom } from "./clipboard/clipboard.ts";
import {
  answersOf,
  type Found,
  FoundNote,
  foundOf,
  FoundRow,
  isUnfinished,
  twinsOf,
} from "./found.tsx";
import { endLoss, Losses, lossesIn } from "./losses.tsx";
import {
  type PastedPicture,
  type PastedPictures,
  PICTURE,
} from "./plain-question.ts";
import { blocksOf, MAX_BLOCKS } from "./reading/reading.ts";
import { RightAnswers } from "./right-answers.tsx";
import { type Pasted, Saving } from "./saving.tsx";

/** The lines shown of the text. */
const LINES = 12;

/**
 * The question `found`, once it is saved, as it is chosen for a section. It
 * has no version yet, so that the section reads it from the item bank.
 */
function chosenOf({ name, question, points, item = "" }: Found): Chosen {
  const given = question.options.map((option) =>
    pointsOf(option.points ?? "0"),
  );
  return {
    id: item,
    title: name,
    version: 0,
    questions: 1,
    points: points === undefined ? Math.max(...given) : pointsOf(points),
  };
}

/**
 * The way on: to the section the questions are chosen for, the passage they are
 * about, or a new test of them; and those saved whole, each a link to it.
 */
function Saved({
  draftKey,
  found,
  next,
}: {
  readonly draftKey: string;
  readonly found: readonly Found[];
  readonly next: Parent;
}): ReactNode {
  const drafts = useDrafts();
  // The form keeps its draft for the last time as it goes.
  useEffect(() => {
    drafts.discard(draftKey);
  }, [drafts, draftKey]);
  return (
    <>
      <div>
        <ActionLink to={next.to} variant="primary">
          {next.title}
        </ActionLink>
      </div>
      {found.length === 0 ? null : (
        <ul className="provatia-rows">
          {found.map((each) => (
            <Row
              key={each.words}
              title={
                <Link to={`/item-bank/${each.item ?? ""}`}>{each.name}</Link>
              }
            >
              <FoundNote {...each} />
            </Row>
          ))}
        </ul>
      )}
    </>
  );
}

/** The greatest number of a picture in `text` or of `pictures`, or 0. */
function lastNumber(text: string, pictures: PastedPictures): number {
  return Math.max(
    0,
    ...Array.from(text.matchAll(PICTURE), ([, number]) => Number(number)),
    ...Object.keys(pictures).map(Number),
  );
}

/**
 * Puts `text` into the field that has the focus, by the only commands that
 * the field can undo. Chromium and WebKit insert a text line by line, which
 * took a second for 200 questions, and markup as a whole in 5 ms; Firefox
 * takes no markup in a field, and a text as a whole.
 */
function insertAtOnce(text: string): void {
  const markup = text.replaceAll("&", "&amp;").replaceAll("<", "&lt;");
  // eslint-disable-next-line @typescript-eslint/no-deprecated
  if (!document.execCommand("insertHTML", false, markup)) {
    // eslint-disable-next-line @typescript-eslint/no-deprecated
    document.execCommand("insertText", false, text);
  }
}

/**
 * The field of the text, which stores each picture that comes with what is
 * pasted or dropped, and has a mark stand for it.
 */
function PastedText({
  text,
  language,
  pictures,
  isStoring,
  fault,
  onChange,
  onPicture,
}: {
  readonly text: string;
  readonly language: string;
  readonly pictures: PastedPictures;
  readonly isStoring: boolean;
  /** What the author has to correct in the text. */
  readonly fault: string | undefined;
  readonly onChange: (text: string) => void;
  /** Takes what is known of the picture `number`. */
  readonly onPicture: (number: number, known: Partial<PastedPicture>) => void;
}): ReactNode {
  const { paste: words } = questionStrings.useStrings();
  const { storing, fileRule } = textEditorStrings.useStrings();
  const { store, refusal } = useStoring();
  /** Takes what `event` brings, unless the browser puts in all of it. */
  const take = (event: SyntheticEvent, brought: DataTransfer) => {
    const { target: field } = event;
    const plain = brought.getData("text/plain");
    const pasted = pastedFrom(
      brought,
      words.marks,
      lastNumber(text + plain, pictures) + 1,
    );
    if (pasted.text !== plain && field instanceof HTMLTextAreaElement) {
      event.preventDefault();
      field.focus();
      insertAtOnce(pasted.text);
      for (const { number, file, alt } of pasted.pictures) {
        onPicture(number, { alt });
        void store(file, (name) => onPicture(number, { file: name }));
      }
    }
  };
  return (
    <>
      <div
        onPaste={(event) => take(event, event.clipboardData)}
        // The browser would leave the page for a file.
        onDrop={(event) => take(event, event.dataTransfer)}
      >
        <TextField
          label={words.field}
          lines={LINES}
          autoComplete="off"
          lang={language}
          dir={directionOf(language)}
          value={text}
          onChange={onChange}
          {...(fault === undefined ? {} : { errorMessage: fault })}
        />
      </div>
      {isStoring ? <Notice>{storing}</Notice> : null}
      <RefusalNotice refusal={refusal} rules={{ "/file": fileRule }} isAlone />
    </>
  );
}

/** The example of the page, as a document has it: with a table, not with tabs. */
function Example(): ReactNode {
  const { before, heads, rows, behind } =
    questionStrings.useStrings().paste.example;
  return (
    <div className="staff-question-written">
      <p>{before}</p>
      <Table
        label={heads.join(", ")}
        columns={heads.map((name, column) => ({
          id: name,
          name,
          isRowHeader: column === 0,
          cell: (row: readonly string[]) => row[column],
        }))}
        rows={rows}
        rowKey={([statement = ""]) => statement}
      />
      <p>{behind}</p>
    </div>
  );
}

/** The text, and what was read of it. */
function PasteForm({
  draftKey,
  passage,
  home,
  onEnd,
}: {
  readonly draftKey: string;
  /** The passage that every question is about, if they are about one. */
  readonly passage: string | undefined;
  /** The root of that passage, where the pictures of its questions lie. */
  readonly home: string | undefined;
  /** Takes the questions, each with its item once it has one, as a saving ends. */
  readonly onEnd: (found: readonly Found[]) => void;
}): ReactNode {
  const editor = questionStrings.useStrings();
  const { paste: words, rules } = editor;
  const { itemBank } = itemBankStrings.useStrings();
  const { handover } = useStrings();
  const first = useFirstLanguage();
  const query = useQuery();
  // What one answer gives in the section that opened the page, if one did.
  const [least, most] = [query.get("least"), query.get("most")];
  const asked =
    least === null || most === null
      ? undefined
      : { least: Number(least), most: Number(most) };
  const mustGive = useMustGive();
  const [pasted, setPasted] = useDraft<Pasted>(
    draftKey,
    useMemo(
      () => ({
        batch: crypto.randomUUID(),
        language: first,
        text: "",
        topic: "",
        points: writtenDecimal(query.get("points") ?? "1"),
        wrongCosts: least?.startsWith("-")
          ? writtenDecimal(least.slice(1))
          : undefined,
        pictures: {},
        ownPoints: {},
        rights: {},
        saved: {},
      }),
      [first, query, least],
    ),
  );
  const [isSaving, setIsSaving] = useState(false);
  const [isStoring, setIsStoring] = useState(false);
  /** That a press found something to correct: another object for each. */
  const [fault, setFault] = useState<object>();
  const isChecked = fault !== undefined;
  const form = useRefusalFocus<HTMLDivElement>(fault);
  const { language, text, topic, points, wrongCosts } = pasted;
  const { root = home, pictures } = pasted;
  // A long text is read once the browser has time for it, and not again for
  // each picture while more are on their way.
  const settled = useDeferredValue(text);
  const stored = isStoring ? undefined : pictures;
  const blocks = useMemo(
    () =>
      blocksOf(
        settled,
        (number) => stored === undefined || stored[number]?.file !== undefined,
      ),
    [settled, stored],
  );
  const isRead = settled === text;
  const read = blocks.slice(0, MAX_BLOCKS);
  const found = foundOf(read, pasted);
  const unread = read.filter((block) => block.kind === "unread");
  const others = found.filter(({ item }) => item === undefined);
  const [twins] = others.flatMap(({ number, question }) =>
    twinsOf(question, editor.statement).map((each) => ({ number, ...each })),
  );
  const change = (changed: Partial<Pasted>) => {
    setPasted((before) => ({ ...before, ...changed }));
  };
  const costRefused =
    wrongCosts !== undefined &&
    wrongCosts.trim() !== "" &&
    !isPoints(wrongCosts);

  /** Whether the questions can be saved; what stands in the way says so. */
  const begin = () => {
    const isWhole =
      !others.some(isUnfinished) &&
      [points, ...others.map((each) => each.points ?? points)].every(
        isPoints,
      ) &&
      !costRefused &&
      !isTooLong(topic);
    if (isWhole) {
      setIsSaving(true);
    } else {
      setFault({});
    }
    return isWhole;
  };

  return (
    <div ref={form} className="staff-question-pasted">
      <div className="staff-form" inert={isSaving}>
        <FilesOf
          root={root}
          path=""
          onRoot={(made) => change({ root: made })}
          onStoring={setIsStoring}
        >
          <PastedText
            text={text}
            language={language}
            pictures={pictures}
            isStoring={isStoring}
            fault={
              isChecked && twins !== undefined
                ? words.twinRule(twins.number, twins.twin, twins.name)
                : undefined
            }
            onChange={(entered) => change({ text: entered })}
            onPicture={(number, known) => {
              setPasted(({ pictures: before, ...others }) => ({
                ...others,
                pictures: {
                  ...before,
                  [number]: { alt: null, ...before[number], ...known },
                },
              }));
            }}
          />
        </FilesOf>
        {asked === undefined || asked.least <= 0 ? null : (
          <Notice>
            {words.ownPoints(asked.least, asked.most)} {words.exampleOfPoints}
          </Notice>
        )}
      </div>
      <span role="status" className="provatia-visually-hidden">
        {text === ""
          ? null
          : unread.length === 0
            ? words.found(found.length)
            : `${words.found(found.length)}. ${words.unreadOf(unread.length)}.`}
      </span>
      {text === "" ? (
        <section className="staff-section">
          <h2>{words.exampleTitle}</h2>
          <Example />
          <p>{words.exampleOfStatements}</p>
          <p>{words.exampleOfSeveral}</p>
          <p>{words.exampleOfExplanation}</p>
          <p>{words.exampleOfKeys}</p>
          <p>{words.exampleOfPoints}</p>
          <p>{words.exampleOfEssay}</p>
          <p>{words.fromSpreadsheet}</p>
        </section>
      ) : null}
      {found.length === 0 ? null : (
        <section className="staff-section" inert={isSaving}>
          <h2>{words.found(found.length)}</h2>
          <p>
            {words.asSeen}
            {others.length === found.length ? ` ${words.kept}` : null}
          </p>
          <div>
            {found.map((each, index) => (
              <FoundRow
                key={index}
                found={each}
                isFirst={index === 0}
                language={language}
                entered={pasted}
                mustGive={
                  asked === undefined ||
                  areAlike(answersOf(each, wrongCosts), [asked])
                    ? undefined
                    : mustGive([asked])
                }
                fault={fault}
                onChange={change}
              />
            ))}
          </div>
        </section>
      )}
      {unread.length === 0 ? null : (
        <section className="staff-section">
          <h2>{words.unread}</h2>
          {unread.some(({ lacksHeadings }) => lacksHeadings) ? (
            <>
              <p>{words.withoutHeadings}</p>
              <CopyField
                label={words.headings}
                value={words.headingsToCopy}
                copyLabel={words.copyHeadings}
                copiedText={handover.copied}
                notCopiedText={handover.notCopied}
              />
            </>
          ) : (
            <>
              <p>{words.unreadPurpose}</p>
              <ul className="provatia-rows">
                {unread.map(({ start }, index) => (
                  <Row key={index} title={start} />
                ))}
              </ul>
            </>
          )}
        </section>
      )}
      {blocks.length > MAX_BLOCKS ? (
        <Notice>{words.tooMany(MAX_BLOCKS)}</Notice>
      ) : null}
      {found.length === 0 ? null : (
        <div className="staff-section">
          <div className="staff-form" inert={isSaving}>
            <div className="staff-question-points">
              <TextField
                label={words.points}
                inputMode="decimal"
                autoComplete="off"
                value={points}
                onChange={(typed) => change({ points: typed })}
                {...(isChecked && !isPoints(points)
                  ? { errorMessage: rules.points }
                  : {})}
              />
              {wrongCosts === undefined ? null : (
                <TextField
                  label={editor.wrongCosts}
                  description={editor.emptyForNone}
                  inputMode="decimal"
                  autoComplete="off"
                  value={wrongCosts}
                  onChange={(typed) => change({ wrongCosts: typed })}
                  {...(isChecked && costRefused
                    ? { errorMessage: rules.wrongCosts }
                    : {})}
                />
              )}
            </div>
            <TopicField
              value={topic}
              errorMessage={
                isChecked && isTooLong(topic)
                  ? itemBank.topicRules["/topic"]
                  : undefined
              }
              onChange={(entered) => change({ topic: entered })}
            />
            <LanguageField
              value={language}
              onChange={(chosen) => change({ language: chosen })}
            />
          </div>
          <RightAnswers found={found} />
          <Saving
            draftKey={draftKey}
            pasted={pasted}
            found={found}
            passage={passage}
            isReady={isRead && !isStoring}
            onBegin={begin}
            onEnd={(saved) => {
              const kept = { ...pasted, saved };
              setIsSaving(false);
              setPasted(kept);
              onEnd(foundOf(read, kept));
            }}
          />
        </div>
      )}
    </div>
  );
}

/** The page of pasted questions, and then of those saved. */
export function PasteQuestions(): ReactNode {
  const { paste: words } = questionStrings.useStrings();
  const { itemBank } = itemBankStrings.useStrings();
  const { section: ofSection } = newTestStrings.useStrings();
  const { passage, about, ...namedPassage } = useNamedPassage();
  const { section, choose, ...namedSection } = useNamedSection();
  const [saved, setSaved] = useState<readonly Found[]>();
  const drafts = useDrafts();
  // What the opener states is of its place, and so is the text pasted there.
  const draftKey = `pasted ${useQuery().toString()}`.trim();
  const [losses, setLosses] = useState(() => lossesIn(drafts));
  const whole = saved?.filter(({ block }) => block.leftOut.length === 0);
  const { parent } = section === undefined ? namedPassage : namedSection;
  const items = saved?.map(({ item }) => item) ?? [];
  const next =
    section !== undefined
      ? parent
      : passage !== undefined
        ? { to: parent.to, title: words.toPassage }
        : {
            to: `/item-bank/assembly?item=${items.join(",")}`,
            title: itemBank.putInNewTest(items.length),
          };
  return namedPassage.isUnread || namedSection.isUnread ? (
    <UnreadPage
      title={words.title}
      parent={parent}
      refusal={namedPassage.refusal ?? namedSection.refusal}
    />
  ) : (
    <Page
      title={saved === undefined ? words.title : words.done(saved.length)}
      parent={parent}
      {...(saved === undefined
        ? {
            lead: (
              <>
                {about === undefined ? null : (
                  <p>{words.about(about.passage.title)}</p>
                )}
                <p>{words.purpose}</p>
              </>
            ),
          }
        : section !== undefined && {
            lead: <p>{ofSection.pasted(saved.length, section)}</p>,
          })}
    >
      <Losses
        losses={losses}
        onEnd={(item) => {
          endLoss(drafts, item);
          setLosses(lossesIn(drafts));
        }}
      />
      {whole === undefined ? (
        <Restorable key={draftKey} draftKey={draftKey}>
          <PasteForm
            draftKey={draftKey}
            passage={passage}
            home={about?.root}
            onEnd={(found) => {
              setLosses(lossesIn(drafts));
              if (found.every(({ item }) => item !== undefined)) {
                choose(found.map(chosenOf));
                setSaved(found);
                focusHeading();
              }
            }}
          />
        </Restorable>
      ) : (
        <Saved draftKey={draftKey} found={whole} next={next} />
      )}
    </Page>
  );
}
