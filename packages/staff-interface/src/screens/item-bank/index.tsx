/**
 * The item bank area: the content of the organisation, writing a question or a
 * passage, importing a package, making a question set, making a test from a
 * template or assembling one, and the screen of a content object, from which a
 * version is read, changed, previewed, exported, and deleted.
 */
import type { ComponentType } from "react";

import type { Language } from "../../locales/locale.ts";
import {
  newTestStrings,
  questionStrings,
  textEditorStrings,
} from "../../locales/part-strings.ts";
import { part, type Part } from "../../navigation/parts.tsx";
import { screenAt, type ScreenPath } from "../../navigation/paths.ts";
import { preloadWhenNeared } from "../../navigation/routing.tsx";
import type { PathsOf, Screens } from "../screens.ts";
import { ChangedTest, NewAssembly } from "./assembly/screens.tsx";
import { ContentScreen } from "./content.tsx";
import { ImportPackage } from "./import.tsx";
import "./item-bank.css";
import { ItemBank } from "./list.tsx";

/** The part `load` imports, once the strings of `words` are loaded too. */
function partWith<Props extends object>(
  words: readonly { readonly load: (language: Language) => Promise<unknown> }[],
  load: () => Promise<ComponentType<Props>>,
): Part<Props> {
  return part(async (language) => {
    const [loaded] = await Promise.all([
      load(),
      ...words.map((strings) => strings.load(language)),
    ]);
    return loaded;
  });
}

/** The strings of the editor of a question or a passage. */
const EDITOR_WORDS = [questionStrings, textEditorStrings];

// The previews load the player.
const PreviewScreen = part(
  async () => (await import("./preview.tsx")).PreviewScreen,
);
const QuestionPreviewScreen = partWith(
  [questionStrings],
  async () => (await import("./preview.tsx")).QuestionPreviewScreen,
);
const ChangePreviewScreen = partWith(
  [questionStrings],
  async () => (await import("./preview.tsx")).ChangePreviewScreen,
);

const NewQuestion = partWith(
  EDITOR_WORDS,
  async () => (await import("./question/editor.tsx")).NewQuestion,
);
const ChangedQuestion = partWith(
  EDITOR_WORDS,
  async () => (await import("./question/editor.tsx")).ChangedQuestion,
);
const NewPassage = partWith(
  EDITOR_WORDS,
  async () => (await import("./question/passage.tsx")).NewPassage,
);
const ChangedPassage = partWith(
  EDITOR_WORDS,
  async () => (await import("./question/passage.tsx")).ChangedPassage,
);
const PasteQuestions = partWith(
  [...EDITOR_WORDS, newTestStrings],
  async () =>
    (await import("./question/paste/paste-questions.tsx")).PasteQuestions,
);

const NewQuestionSet = part(
  async () => (await import("./assembly/question-set.tsx")).NewQuestionSet,
);
const ChangedQuestionSet = part(
  async () => (await import("./assembly/question-set.tsx")).ChangedQuestionSet,
);

const NewTest = partWith(
  [newTestStrings],
  async () => (await import("./new-test/ways.tsx")).NewTest,
);
const Templates = partWith(
  [newTestStrings],
  async () => (await import("./new-test/templates.tsx")).Templates,
);
const Template = partWith(
  [newTestStrings],
  async () => (await import("./new-test/template.tsx")).Template,
);
const SectionScreen = partWith(
  [newTestStrings],
  async () => (await import("./new-test/section.tsx")).SectionScreen,
);

/** What loads as soon as a link to its screen is pointed at or focused. */
const NEARED: Partial<Record<ScreenPath, Pick<Part<object>, "preload">>> = {
  "/item-bank/:content/versions/:version/preview": PreviewScreen,
  "/item-bank/questions/new": NewQuestion,
  "/item-bank/passages/new": NewPassage,
  "/item-bank/question-sets/new": NewQuestionSet,
  "/item-bank/questions/paste": PasteQuestions,
  "/item-bank/new-test": NewTest,
  "/item-bank/templates": Templates,
  "/item-bank/templates/:template": Template,
  "/item-bank/templates/:template/sections/:section": SectionScreen,
};

preloadWhenNeared((path, language) => {
  const screen = screenAt(path)?.screen;
  void (screen && NEARED[screen])?.preload(language);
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
