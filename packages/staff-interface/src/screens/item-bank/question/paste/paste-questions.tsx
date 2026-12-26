/**
 * The page of pasted questions: what was read of them is shown before any is
 * saved, and each is saved on its own, under a key that its words give it, so
 * that saving again after an interruption repeats none.
 */
import { focusHeading } from "../../../../heading.ts";
import "../question.css";
import type { Question, StoredQuestion } from "@provatia/platform-client";
import { directionOf } from "@provatia/player-components/direction";
import {
  type ReactNode,
  type SyntheticEvent,
  useDeferredValue,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";

import { useOperation } from "../../../../api/operation.ts";
import { RefusalNotice } from "../../../../api/refusal.tsx";
import {
  Button,
  Notice,
  Row,
  TextField,
} from "../../../../components/index.ts";
import { useDrafts } from "../../../../forms/draft-store.tsx";
import { Restorable, useDraft } from "../../../../forms/drafts.tsx";
import { useRefusalFocus } from "../../../../forms/form.tsx";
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
import { fileUnder, isTooLong, TopicField } from "../../topic.tsx";
import {
  LanguageField,
  rememberLanguage,
  useFirstLanguage,
} from "../language-field.tsx";
import { isPoints, pointsOf } from "../answers/asked.ts";
import { FilesOf, useStoring } from "../files.tsx";
import { useNamedPassage } from "../named-passage.ts";
import { pastedFrom } from "./clipboard.ts";
import {
  answersOf,
  costOf,
  type Entered,
  type Found,
  FoundNote,
  foundOf,
  FoundRow,
  isUnfinished,
  LeftOutNote,
  twinsOf,
} from "./found.tsx";
import {
  numbersOfPictures,
  type PastedPicture,
  type PastedPictures,
  PICTURE,
  questionOf,
} from "./plain-question.ts";
import { blocksOf, type LeftOut, MAX_BLOCKS } from "./reading.ts";

/** The lines shown of the text. */
const LINES = 12;

/** The key under which the questions saved without what they had are kept. */
const LOSSES = "pasted losses";

/** A question that was saved without something its document had. */
interface Loss {
  readonly item: string;
  readonly language: string;
  readonly text: string;
  readonly leftOut: readonly LeftOut[];
}

/** Those `drafts` holds. */
function lossesIn(drafts: ReturnType<typeof useDrafts>): readonly Loss[] {
  return (drafts.read(LOSSES) as readonly Loss[] | undefined) ?? [];
}

/** What is entered on the page. */
interface Pasted extends Entered {
  /** Tells the questions of this text from the same ones pasted another day. */
  readonly batch: string;
  readonly text: string;
  /** The topic all of them are filed under, empty for none. */
  readonly topic: string;
}

/** The idempotency key of `question` in the text `batch`. */
async function keyOf(batch: string, question: Question): Promise<string> {
  const digest = await crypto.subtle.digest(
    "SHA-256",
    new TextEncoder().encode(batch + JSON.stringify(question)),
  );
  return Array.from(new Uint8Array(digest), (byte) =>
    byte.toString(16).padStart(2, "0"),
  ).join("");
}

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
 * The questions saved without something, which a candidate reads as whole:
 * each stays here until it was opened or put aside.
 */
function Losses({
  losses,
  onEnd,
}: {
  readonly losses: readonly Loss[];
  /** Takes the question of `item` out of the list. */
  readonly onEnd: (item: string) => void;
}): ReactNode {
  const { paste: words } = questionStrings.useStrings();
  return losses.length === 0 ? null : (
    <section className="staff-section">
      <h2>{words.losses}</h2>
      <p>{words.lossesPurpose}</p>
      <ul className="provatia-rows">
        {losses.map(({ item, language, text, leftOut }) => (
          <Row
            key={item}
            title={
              <Link
                to={`/item-bank/${item}/revision`}
                onFollow={() => onEnd(item)}
              >
                <span lang={language} dir={directionOf(language)}>
                  {text}
                </span>
              </Link>
            }
            actions={
              <Button
                variant="text"
                label={words.putAsideOf(text)}
                onPress={() => {
                  onEnd(item);
                  // The button that had the focus goes with its row.
                  focusHeading();
                }}
              >
                {words.putAside}
              </Button>
            }
          >
            <LeftOutNote leftOut={leftOut} />
          </Row>
        ))}
      </ul>
    </section>
  );
}

/**
 * The questions that were saved whole, each a link to it, and the way on: to
 * the section they are chosen for, the passage they are about, or all questions.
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
      <div>
        <ActionLink to={next.to} variant="primary">
          {next.title}
        </ActionLink>
      </div>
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

/** The text, and what was read of it. */
function PasteForm({
  draftKey,
  passage,
  home,
  onLoss,
  onSaved,
}: {
  readonly draftKey: string;
  /** The passage that every question is about, if they are about one. */
  readonly passage: string | undefined;
  /** The root of that passage, where the pictures of its questions lie. */
  readonly home: string | undefined;
  /** Keeps a question that was saved without something. */
  readonly onLoss: (loss: Loss) => void;
  readonly onSaved: (found: readonly Found[]) => void;
}): ReactNode {
  const editor = questionStrings.useStrings();
  const { paste: words, rules } = editor;
  const { itemBank } = itemBankStrings.useStrings();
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
        points: query.get("points") ?? "1",
        wrongCosts: least?.startsWith("-") ? least.slice(1) : undefined,
        pictures: {},
        ownPoints: {},
        rights: {},
        saved: {},
      }),
      [first, query, least],
    ),
  );
  const saving = useOperation();
  const [isSaving, setIsSaving] = useState(false);
  const [isStoring, setIsStoring] = useState(false);
  /** That a press found something to correct: another object for each. */
  const [fault, setFault] = useState<object>();
  const isChecked = fault !== undefined;
  const form = useRefusalFocus<HTMLDivElement>(fault);
  const isLeft = useRef(false);
  useEffect(() => {
    isLeft.current = false;
    return () => {
      isLeft.current = true;
    };
  }, []);
  const { batch, language, text, topic, points, wrongCosts } = pasted;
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
    twinsOf(question).map((each) => ({ number, ...each })),
  );
  const change = (changed: Partial<Pasted>) => {
    setPasted((before) => ({ ...before, ...changed }));
  };
  const costRefused =
    wrongCosts !== undefined &&
    wrongCosts.trim() !== "" &&
    !isPoints(wrongCosts);

  const save = async () => {
    if (
      others.some(isUnfinished) ||
      ![points, ...others.map((each) => each.points ?? points)].every(
        isPoints,
      ) ||
      costRefused ||
      isTooLong(topic)
    ) {
      setFault({});
      return;
    }
    setIsSaving(true);
    const items = new Map<string, string>();
    for (const { words: named, name, block, content, ...each } of others) {
      const { [named]: earlier } = pasted.saved;
      const cost = costOf(each, wrongCosts);
      const question = {
        ...questionOf(each.question, pictures, language),
        ...(each.points !== undefined && { points: pointsOf(each.points) }),
        ...(cost !== undefined && { wrong_costs: pointsOf(cost) }),
        // One about a passage lies where the passage does.
        ...(earlier !== undefined
          ? { version: earlier.version }
          : passage !== undefined
            ? { passage }
            : numbersOfPictures(each.question).length > 0 && { root }),
      };
      const stored = await saving.send<StoredQuestion>(
        "POST",
        earlier === undefined
          ? "/v1/questions"
          : `/v1/questions/${earlier.item}/versions`,
        { body: question, key: await keyOf(batch, question) },
      );
      const isStored =
        stored !== undefined &&
        (topic.trim() === "" ||
          (await fileUnder(saving, stored.value.id, topic)));
      if (!isStored || isLeft.current) {
        // The operation shows why, and what is saved stays saved. A page that
        // was left keeps no more of it, and so saves no more: the question
        // just sent is sent again under its key.
        setIsSaving(false);
        return;
      }
      const { id, version } = stored.value;
      items.set(named, id);
      if (block.leftOut.length > 0) {
        onLoss({ item: id, language, text: name, leftOut: block.leftOut });
      }
      setPasted((before) => ({
        ...before,
        saved: { ...before.saved, [named]: { item: id, version, content } },
      }));
    }
    rememberLanguage(language);
    onSaved(
      found.map((each) => ({
        ...each,
        item: each.item ?? items.get(each.words),
      })),
    );
  };

  return (
    <div ref={form} className="staff-section">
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
                ? words.twinRule(twins.number, twins.twin, twins.id)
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
        <div className="staff-question-points">
          <div className="staff-question-worth">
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
          </div>
          {wrongCosts === undefined ? null : (
            <div className="staff-question-worth">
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
            </div>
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
      <span role="status" className="provatia-visually-hidden">
        {text === "" ? null : words.found(found.length)}
      </span>
      {text === "" ? (
        <section className="staff-section">
          <h2>{words.exampleTitle}</h2>
          <p className="staff-question-written">{words.example}</p>
          <p>{words.fromSpreadsheet}</p>
          <p>{words.exampleOfSeveral}</p>
          <p>{words.exampleOfExplanation}</p>
          <p>{words.exampleOfKeys}</p>
          <p>{words.exampleOfPoints}</p>
          <p>{words.exampleOfEssay}</p>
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
          <p>{words.unreadPurpose}</p>
          <ul className="provatia-rows">
            {unread.map(({ start }, index) => (
              <Row key={index} title={`${start} \u2026`} />
            ))}
          </ul>
        </section>
      )}
      {blocks.length > MAX_BLOCKS ? (
        <Notice>{words.tooMany(MAX_BLOCKS)}</Notice>
      ) : null}
      <RefusalNotice refusal={saving.refusal} />
      {isSaving ? <Notice>{editor.saving}</Notice> : null}
      {found.length === 0 ? null : (
        <div className="staff-actions">
          <Button
            variant="primary"
            isDisabled={!isRead || isStoring}
            onPress={async () => {
              if (!isSaving) {
                await save();
              }
            }}
          >
            {others.length === found.length
              ? words.save(found.length)
              : words.saveOthers(others.length)}
          </Button>
          <p role="status">
            {others.length === found.length
              ? null
              : words.keptOf(found.length - others.length, found.length)}
          </p>
        </div>
      )}
    </div>
  );
}

/** The page of pasted questions, and then of those saved. */
export function PasteQuestions(): ReactNode {
  const { paste: words } = questionStrings.useStrings();
  const { section: ofSection } = newTestStrings.useStrings();
  const { passage, about, ...namedPassage } = useNamedPassage();
  const { section, choose, ...namedSection } = useNamedSection();
  const [saved, setSaved] = useState<readonly Found[]>();
  const drafts = useDrafts();
  // What the opener states is of its place, and so is the text pasted there.
  const draftKey = `pasted ${useQuery().toString()}`.trim();
  const [losses, setLosses] = useState(() => lossesIn(drafts));
  // They are kept at once: a link that is followed takes the page with it.
  const keepLosses = (kept: readonly Loss[]) => {
    if (kept.length === 0) {
      drafts.discard(LOSSES);
    } else {
      drafts.keep(LOSSES, kept);
    }
    setLosses(kept);
  };
  const whole = saved?.filter(({ block }) => block.leftOut.length === 0);
  const { parent } = section === undefined ? namedPassage : namedSection;
  const next =
    section !== undefined
      ? parent
      : passage === undefined
        ? { to: parent.to, title: words.toList }
        : { to: parent.to, title: words.toPassage };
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
          keepLosses(lossesIn(drafts).filter((loss) => loss.item !== item));
        }}
      />
      {whole === undefined ? (
        <Restorable key={draftKey} draftKey={draftKey}>
          <PasteForm
            draftKey={draftKey}
            passage={passage}
            home={about?.root}
            onLoss={(loss) => {
              const others = lossesIn(drafts).filter(
                ({ item }) => item !== loss.item,
              );
              keepLosses([...others, loss]);
            }}
            onSaved={(found) => {
              choose(found.map(chosenOf));
              setSaved(found);
              focusHeading();
            }}
          />
        </Restorable>
      ) : (
        <Saved draftKey={draftKey} found={whole} next={next} />
      )}
    </Page>
  );
}
