/**
 * The item bank area: the content of the organisation, writing a question or a
 * passage, importing a package, making a question set, making a test from a
 * template or assembling one, and the screen of a content object, from which a
 * version is read, changed, previewed, exported, and deleted.
 */
import "./item-bank.css";
import type { Language } from "../../locales/locale.ts";
import { newTestStrings } from "../../locales/new-test/strings.ts";
import { questionStrings } from "../../locales/question/strings.ts";
import { textEditorStrings } from "../../locales/text-editor/strings.ts";
import { part } from "../../navigation/parts.tsx";
import { screenAt } from "../../navigation/paths.ts";
import { preloadWhenNeared } from "../../navigation/routing.tsx";
import type { PathsOf, Screens } from "../screens.ts";
import { ChangedTest, NewAssembly } from "./assembly/screens.tsx";
import { ContentScreen } from "./content.tsx";
import { ImportPackage } from "./import.tsx";
import { ItemBank } from "./list.tsx";

/** The preview, which loads the player. */
const PreviewScreen = part(
  async () => (await import("./preview.tsx")).PreviewScreen,
);

/** The preview of a question that is not saved. */
const QuestionPreviewScreen = part(async (language) => {
  const [{ QuestionPreviewScreen: Loaded }] = await Promise.all([
    import("./preview.tsx"),
    questionStrings.load(language),
  ]);
  return Loaded;
});

/** The preview of a change of a question. */
const ChangePreviewScreen = part(async (language) => {
  const [{ ChangePreviewScreen: Loaded }] = await Promise.all([
    import("./preview.tsx"),
    questionStrings.load(language),
  ]);
  return Loaded;
});

/** Loads the words of the editor in `language`. */
function loadEditorWords(language: Language): Promise<unknown> {
  return Promise.all([
    questionStrings.load(language),
    textEditorStrings.load(language),
  ]);
}

/** The screen of a new question, which loads the editor. */
const NewQuestion = part(async (language) => {
  const [{ NewQuestion: Loaded }] = await Promise.all([
    import("./question/editor.tsx"),
    loadEditorWords(language),
  ]);
  return Loaded;
});

/** The screen that changes a question. */
const ChangedQuestion = part(async (language) => {
  const [{ ChangedQuestion: Loaded }] = await Promise.all([
    import("./question/editor.tsx"),
    loadEditorWords(language),
  ]);
  return Loaded;
});

/** The screen of a new passage. */
const NewPassage = part(async (language) => {
  const [{ NewPassage: Loaded }] = await Promise.all([
    import("./question/passage.tsx"),
    loadEditorWords(language),
  ]);
  return Loaded;
});

/** The screen that changes a passage. */
const ChangedPassage = part(async (language) => {
  const [{ ChangedPassage: Loaded }] = await Promise.all([
    import("./question/passage.tsx"),
    loadEditorWords(language),
  ]);
  return Loaded;
});

/** The screen of a new question set. */
const NewQuestionSet = part(
  async () => (await import("./assembly/question-set.tsx")).NewQuestionSet,
);

/** The screen that changes a question set. */
const ChangedQuestionSet = part(
  async () => (await import("./assembly/question-set.tsx")).ChangedQuestionSet,
);

/** The choice between the ways to a new test. */
const NewTest = part(async (language) => {
  const [{ NewTest: Loaded }] = await Promise.all([
    import("./new-test/ways.tsx"),
    newTestStrings.load(language),
  ]);
  return Loaded;
});

/** The list of the test templates. */
const Templates = part(async (language) => {
  const [{ Templates: Loaded }] = await Promise.all([
    import("./new-test/templates.tsx"),
    newTestStrings.load(language),
  ]);
  return Loaded;
});

/** The test of a template. */
const Template = part(async (language) => {
  const [{ Template: Loaded }] = await Promise.all([
    import("./new-test/template.tsx"),
    newTestStrings.load(language),
  ]);
  return Loaded;
});

/** A section of the test of a template. */
const SectionScreen = part(async (language) => {
  const [{ SectionScreen: Loaded }] = await Promise.all([
    import("./new-test/section.tsx"),
    newTestStrings.load(language),
  ]);
  return Loaded;
});

/** The page of pasted questions. */
const PasteQuestions = part(async (language) => {
  const [{ PasteQuestions: Loaded }] = await Promise.all([
    import("./question/paste/paste-questions.tsx"),
    questionStrings.load(language),
    newTestStrings.load(language),
  ]);
  return Loaded;
});

preloadWhenNeared((path, language) => {
  switch (screenAt(path)?.screen) {
    case "/item-bank/:content/versions/:version/preview":
      void PreviewScreen.preload(language);
      break;
    case "/item-bank/questions/new":
      void NewQuestion.preload(language);
      break;
    case "/item-bank/passages/new":
      void NewPassage.preload(language);
      break;
    case "/item-bank/question-sets/new":
      void NewQuestionSet.preload(language);
      break;
    case "/item-bank/questions/paste":
      void PasteQuestions.preload(language);
      break;
    case "/item-bank/new-test":
      void NewTest.preload(language);
      break;
    case "/item-bank/templates":
      void Templates.preload(language);
      break;
    case "/item-bank/templates/:template":
      void Template.preload(language);
      break;
    case "/item-bank/templates/:template/sections/:section":
      void SectionScreen.preload(language);
      break;
    default:
  }
});

/** The number of a version that a segment of a path names, if it does. */
function versionOf(segment: string): number | undefined {
  return /^[1-9]\d{0,8}$/.test(segment) ? Number(segment) : undefined;
}

/** The screens of the area. */
export const itemBankScreens: Screens<PathsOf<"/item-bank">> = {
  "/item-bank": (_, { scopes }) => <ItemBank scopes={scopes} />,
  "/item-bank/import": (_, { scopes }) =>
    scopes.includes("content:write") ? <ImportPackage /> : undefined,
  "/item-bank/new-test": (_, { scopes }) =>
    scopes.includes("content:write") ? <NewTest /> : undefined,
  "/item-bank/templates": (_, { scopes }) =>
    scopes.includes("content:write") ? <Templates /> : undefined,
  "/item-bank/templates/:template": ({ template }, { scopes }) =>
    scopes.includes("content:write") ? (
      <Template key={template} id={template} />
    ) : undefined,
  "/item-bank/templates/:template/sections/:section": (
    { template, section },
    { scopes },
  ) =>
    scopes.includes("content:write") ? (
      <SectionScreen
        key={`${template} ${section}`}
        template={template}
        section={section}
      />
    ) : undefined,
  "/item-bank/assembly": (_, { scopes }) =>
    scopes.includes("content:write") ? <NewAssembly /> : undefined,
  "/item-bank/questions/new": (_, { scopes }) =>
    scopes.includes("content:write") ? <NewQuestion /> : undefined,
  "/item-bank/questions/paste": (_, { scopes }) =>
    scopes.includes("content:write") ? <PasteQuestions /> : undefined,
  "/item-bank/questions/new/preview": (_, { scopes }) =>
    scopes.includes("content:write") ? <QuestionPreviewScreen /> : undefined,
  "/item-bank/passages/new": (_, { scopes }) =>
    scopes.includes("content:write") ? <NewPassage /> : undefined,
  "/item-bank/question-sets/new": (_, { scopes }) =>
    scopes.includes("content:write") ? <NewQuestionSet /> : undefined,
  "/item-bank/:content": ({ content }, { scopes }) => (
    <ContentScreen id={content} scopes={scopes} />
  ),
  "/item-bank/:content/revision": ({ content }, { scopes }) =>
    !scopes.includes("content:write") ? undefined : content.startsWith(
        "itm_",
      ) ? (
      <ChangedQuestion id={content} />
    ) : content.startsWith("stm_") ? (
      <ChangedPassage id={content} />
    ) : content.startsWith("sec_") ? (
      <ChangedQuestionSet id={content} />
    ) : (
      <ChangedTest id={content} />
    ),
  "/item-bank/:content/revision/preview": ({ content }, { scopes }) =>
    scopes.includes("content:write") ? (
      <ChangePreviewScreen id={content} />
    ) : undefined,
  "/item-bank/:content/versions/:version": (
    { content, version },
    { scopes },
  ) => {
    const number = versionOf(version);
    return number === undefined ? undefined : (
      <ContentScreen id={content} version={number} scopes={scopes} />
    );
  },
  "/item-bank/:content/versions/:version/preview": ({ content, version }) => {
    const number = versionOf(version);
    return number === undefined ? undefined : (
      <PreviewScreen id={content} version={number} />
    );
  },
};
