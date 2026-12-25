/**
 * The page of pasted questions: what was read of them is shown before any is
 * saved, and each is saved on its own, under a key that its words give it, so
 * that saving again after an interruption repeats none.
 */
import "../question.css";
import type { Question, StoredQuestion } from "@provatia/platform-client";
import {
  type ReactNode,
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
  focusHeading,
  Notice,
  Row,
  TextField,
} from "../../../../components/index.ts";
import { useDrafts } from "../../../../forms/draft-store.tsx";
import { Restorable, useDraft } from "../../../../forms/drafts.tsx";
import { useRefusalFocus } from "../../../../forms/form.tsx";
import { itemBankStrings } from "../../../../locales/item-bank/strings.ts";
import { newTestStrings } from "../../../../locales/new-test/strings.ts";
import { questionStrings } from "../../../../locales/question/strings.ts";
import { Page, type Parent, UnreadPage } from "../../../../navigation/page.tsx";
import { ActionLink, Link, useQuery } from "../../../../navigation/routing.tsx";
import type { Chosen } from "../../new-test/filled.ts";
import { useNamedSection } from "../../new-test/named-section.ts";
import { fileUnder, isTooLong, TopicField } from "../../topic.tsx";
import {
  LanguageField,
  rememberLanguage,
  useFirstLanguage,
} from "../language-field.tsx";
import { isPoints, pointsOf } from "../answers/asked.ts";
import { useNamedPassage } from "../named-passage.ts";
import { directionOf } from "../text/direction.ts";
import { markedText } from "./clipboard.ts";
import {
  type Entered,
  type Found,
  FoundFields,
  FoundNote,
  foundOf,
  LeftOutNote,
} from "./found.tsx";
import { questionOf } from "./plain-question.ts";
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
  readonly language: string;
  readonly text: string;
  /** The topic all of them are filed under, empty for none. */
  readonly topic: string;
  /** What a wrong answer costs, where it may cost anything. */
  readonly wrongCosts?: string | undefined;
}

/** The idempotency key of `question` in the text `batch`. */
async function keyOf(
  batch: string,
  question: Question & { readonly passage?: string },
): Promise<string> {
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
function chosenOf({ block, question, points, item = "" }: Found): Chosen {
  const given = question.options.map((option) => Number(option.points ?? 0));
  return {
    id: item,
    title: block.question.text,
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
                onFollow={() => {
                  onEnd(item);
                }}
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
                <Link to={`/item-bank/${each.item ?? ""}`}>
                  {each.block.question.text}
                </Link>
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

/** The text, and what was read of it. */
function PasteForm({
  draftKey,
  passage,
  onLoss,
  onSaved,
}: {
  readonly draftKey: string;
  /** The passage that every question is about, if they are about one. */
  readonly passage: string | undefined;
  /** Keeps a question that was saved without something. */
  readonly onLoss: (loss: Loss) => void;
  readonly onSaved: (found: readonly Found[]) => void;
}): ReactNode {
  const editor = questionStrings.useStrings();
  const { paste: words, rules } = editor;
  const { itemBank } = itemBankStrings.useStrings();
  const first = useFirstLanguage();
  const query = useQuery();
  const [pasted, setPasted] = useDraft<Pasted>(
    draftKey,
    useMemo(
      () => ({
        batch: crypto.randomUUID(),
        language: first,
        text: "",
        topic: "",
        points: query.get("points") ?? "1",
        wrongCosts: query.get("wrong_costs") ?? undefined,
        ownPoints: {},
        rights: {},
        saved: {},
      }),
      [first, query],
    ),
  );
  const saving = useOperation();
  const [isSaving, setIsSaving] = useState(false);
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
  // A long text is read once the browser has time for it.
  const settled = useDeferredValue(text);
  const blocks = useMemo(() => blocksOf(settled), [settled]);
  const isRead = settled === text;
  const read = blocks.slice(0, MAX_BLOCKS);
  const found = foundOf(read, pasted);
  const unread = read.filter((block) => block.kind === "unread");
  const others = found.filter(({ item }) => item === undefined);
  const change = (changed: Partial<Pasted>) => {
    setPasted((before) => ({ ...before, ...changed }));
  };
  const costRefused =
    wrongCosts !== undefined &&
    wrongCosts.trim() !== "" &&
    !isPoints(wrongCosts);

  const save = async () => {
    const answered = others.flatMap((each) => {
      const { right } = each.question;
      return right === undefined ? [] : [{ ...each, right }];
    });
    if (
      answered.length < others.length ||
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
    for (const { words: named, block, right, ...each } of answered) {
      const question = {
        ...questionOf(each.question, right, language),
        ...(each.points !== undefined && {
          points: pointsOf(each.points),
          ...(wrongCosts !== undefined && {
            wrong_costs: pointsOf(wrongCosts.trim() || "0"),
          }),
        }),
        ...(passage !== undefined && { passage }),
      };
      const stored = await saving.send<StoredQuestion>(
        "POST",
        "/v1/questions",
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
      const { id } = stored.value;
      items.set(named, id);
      if (block.leftOut.length > 0) {
        const { text: lost } = block.question;
        onLoss({ item: id, language, text: lost, leftOut: block.leftOut });
      }
      setPasted((before) => ({
        ...before,
        saved: { ...before.saved, [named]: id },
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
      <div
        className="staff-form"
        inert={isSaving}
        onPaste={(event) => {
          const field = event.target;
          const plain = event.clipboardData.getData("text/plain");
          const marked = markedText(
            plain,
            event.clipboardData.getData("text/html"),
            words.marks,
          );
          if (marked !== plain && field instanceof HTMLTextAreaElement) {
            event.preventDefault();
            // Nothing else inserts a text in a way that the field can undo.
            // eslint-disable-next-line @typescript-eslint/no-deprecated
            document.execCommand("insertText", false, marked);
          }
        }}
      >
        <TextField
          label={words.field}
          description={words.fromSpreadsheet}
          lines={LINES}
          autoComplete="off"
          lang={language}
          dir={directionOf(language)}
          value={text}
          onChange={(entered) => {
            change({ text: entered });
          }}
        />
        <div className="staff-question-points">
          <div className="staff-question-worth">
            <TextField
              label={words.points}
              inputMode="decimal"
              autoComplete="off"
              value={points}
              onChange={(typed) => {
                change({ points: typed });
              }}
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
                onChange={(typed) => {
                  change({ wrongCosts: typed });
                }}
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
          onChange={(entered) => {
            change({ topic: entered });
          }}
        />
        <LanguageField
          value={language}
          onChange={(chosen) => {
            change({ language: chosen });
          }}
        />
      </div>
      <span role="status" className="provatia-visually-hidden">
        {text === "" ? null : words.found(found.length)}
      </span>
      {text === "" ? (
        <section className="staff-section">
          <h2>{words.exampleTitle}</h2>
          <p className="staff-question-written">{words.example}</p>
          <p>{words.exampleOfExplanation}</p>
          <p>{words.exampleOfPoints}</p>
        </section>
      ) : null}
      {found.length === 0 ? null : (
        <section className="staff-section" inert={isSaving}>
          <h2>{words.found(found.length)}</h2>
          <ul className="provatia-rows">
            {found.map((each) => {
              const { question } = each.block;
              return (
                <Row
                  key={each.words}
                  title={
                    <span lang={language} dir={directionOf(language)}>
                      {question.text}
                    </span>
                  }
                  actions={
                    each.item === undefined ? (
                      <FoundFields
                        found={each}
                        entered={pasted}
                        isChecked={isChecked}
                        onChange={change}
                      />
                    ) : undefined
                  }
                >
                  <FoundNote {...each} />
                  {question.explanation === undefined ? null : (
                    <p className="staff-question-written">
                      {`${editor.explanation}: `}
                      <span lang={language} dir={directionOf(language)}>
                        {question.explanation}
                      </span>
                    </p>
                  )}
                </Row>
              );
            })}
          </ul>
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
        <div className="staff-actions staff-question-end">
          <p role="status">
            {others.length === found.length
              ? words.kept
              : words.keptOf(found.length - others.length, found.length)}
          </p>
          <Button
            variant="primary"
            isDisabled={!isRead}
            onPress={() => {
              if (!isSaving) {
                // The operation shows a refusal, and never rejects.
                void save();
              }
            }}
          >
            {others.length === found.length
              ? words.save(found.length)
              : words.saveOthers(others.length)}
          </Button>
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
