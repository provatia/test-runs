/** The fields of what stands for the words and the videos of a text. */
import {
  createContext,
  type ReactNode,
  type RefObject,
  use,
  useMemo,
  useState,
} from "react";

import { RefusalNotice } from "../../../api/refusal.tsx";
import { useFieldIds } from "../../../components/field-parts.tsx";
import {
  Button,
  Checkbox,
  FileField,
  Notice,
  Select,
  useStableCallback,
} from "../../../components/index.ts";
import { AddButtons } from "../../../forms/add-buttons.tsx";
import { Details, useRemoval } from "../../../forms/form.tsx";
import {
  signLanguageOptions,
  useLanguageOptions,
} from "../../../language/languages.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import { questionStrings } from "../../../locales/question/strings.ts";
import { textEditorStrings } from "../../../locales/text-editor/strings.ts";
import {
  type Aids,
  type DraftHelp,
  type DraftVideo,
  helpFaults,
  helpOf,
  isOneLine,
  NO_AIDS,
  type Translation,
  videosOf,
  withHelp,
  withVideo,
  writtenTranslations,
} from "./aids.ts";
import type { Place } from "./answers/asked.ts";
import type { Faults } from "./faults.ts";
import { useAddressOf, useStoring } from "./files.tsx";
import { Film } from "./film.tsx";
import { type PlacesHandle, TextEditor } from "./text/text-editor.tsx";
import { isBlank, placesOf } from "./words.ts";

/** The most translations of the same words, as the platform takes. */
const MAX_TRANSLATIONS = 20;

/** The aids of the question or the passage whose texts stand beneath. */
interface HeldAids {
  readonly aids: Aids;
  readonly onChange: (aids: Aids) => void;
}

const AidsContext = createContext<HeldAids>({
  aids: NO_AIDS,
  onChange: () => undefined,
});

/**
 * Gives the texts of `children`, such as those of parts, the `aids` of the
 * question they are of, by whose names and files they find theirs.
 */
export function AidsOf({
  aids,
  onChange,
  children,
}: HeldAids & { readonly children: ReactNode }): ReactNode {
  const held = useMemo(() => ({ aids, onChange }), [aids, onChange]);
  return <AidsContext value={held}>{children}</AidsContext>;
}

/** The aids beneath an {@link AidsOf}, and what changes them. */
export function useAids(): HeldAids {
  return use(AidsContext);
}

/** A field that takes a file beside the text. */
function StoredFile({
  label,
  isChosen,
  accepts,
  description,
  rule,
  onStore,
}: {
  /** What the button shows. */
  readonly label: string;
  readonly isChosen: boolean;
  /** The media types and extensions the chooser offers. */
  readonly accepts: readonly string[];
  readonly description?: string;
  /** What is said of a file that is refused. */
  readonly rule: string;
  /** Takes the name by which the text calls the file. */
  readonly onStore: (file: string) => void;
}): ReactNode {
  const words = questionStrings.useStrings();
  const { storing } = textEditorStrings.useStrings();
  const { store, isPending, refusal } = useStoring();
  // What was written while the file was stored is kept.
  const take = useStableCallback(onStore);
  return (
    <>
      <FileField
        label={label}
        {...(isChosen ? { fileName: words.videos.isChosen } : {})}
        emptyText={words.none}
        acceptedFileTypes={accepts}
        isDisabled={isPending}
        {...(description === undefined ? {} : { description })}
        onSelect={(file) => {
          // The operation shows a refusal, and never rejects.
          void store(file, take);
        }}
      />
      {isPending ? <Notice>{storing}</Notice> : null}
      <RefusalNotice refusal={refusal} rules={{ "/file": rule }} isAlone />
    </>
  );
}

/** A video of a text, with what is said in it. */
function Video({
  video,
  name,
  language,
  errorMessage,
  onChange,
}: {
  readonly video: DraftVideo;
  /** What it is called among those of the text. */
  readonly name: string;
  /** The language its captions are taken to be in. */
  readonly language: string;
  readonly errorMessage?: string;
  readonly onChange: (video: DraftVideo) => void;
}): ReactNode {
  const words = questionStrings.useStrings().videos;
  const addressOf = useAddressOf();
  const { file, captions, says_nothing: saysNothing = false } = video;
  const languages = useLanguageOptions(captions?.language ?? language);
  const address = addressOf(file);
  const said = captions && addressOf(captions.file);
  return (
    <>
      {address === undefined ? null : (
        <Film
          path={address}
          label={name}
          captions={
            captions && said !== undefined
              ? { path: said, language: captions.language }
              : undefined
          }
        />
      )}
      {saysNothing ? null : (
        <StoredFile
          label={words.chooseCaptions}
          isChosen={captions !== undefined}
          accepts={[".vtt", "text/vtt"]}
          description={words.captionsDescription}
          rule={words.captionsRule}
          onStore={(stored) => {
            onChange({
              file,
              captions: {
                file: stored,
                language: captions?.language ?? language,
              },
            });
          }}
        />
      )}
      {captions === undefined ? null : (
        <Select
          label={words.captionsLanguage}
          options={languages}
          value={captions.language}
          onChange={(chosen) => {
            onChange({ file, captions: { ...captions, language: chosen } });
          }}
        />
      )}
      <Checkbox
        label={words.saysNothing}
        isSelected={saysNothing}
        onChange={(isSelected) => {
          onChange({ file, ...(isSelected ? { says_nothing: true } : {}) });
        }}
        {...(errorMessage === undefined ? {} : { errorMessage })}
      />
    </>
  );
}

/** The videos of `text`, which is in `language`. */
export function Videos({
  text,
  language,
  place,
  faults,
}: {
  readonly text: string;
  readonly language: string;
  readonly place: Place;
  readonly faults: Faults;
}): ReactNode {
  const words = questionStrings.useStrings().videos;
  const { aids, onChange } = useAids();
  const videos = videosOf(text, aids);
  return videos.map((video, index) => {
    const at = place(`video-${String(index)}`);
    const name = words.video(index + 1, videos.length);
    return (
      <fieldset key={video.file} id={at} className="staff-question-beside">
        <legend className="provatia-field-label">{name}</legend>
        <Video
          video={video}
          name={name}
          language={language}
          onChange={(changed) => {
            onChange(withVideo(aids, changed));
          }}
          {...faults.at(at)}
        />
      </fieldset>
    );
  });
}

/**
 * A text of help. It is one line, but where one that was read has more, for
 * as long as it is shown, so that no line of it is lost, nor of one that
 * takes its place as another is removed.
 */
function HelpText({
  id,
  faults,
  more,
  ...editor
}: {
  readonly id: string;
  readonly faults: Faults;
  /** What else is done with it, behind the "More" of a line. */
  readonly more?: { readonly name: string; readonly children: ReactNode };
} & Pick<
  Parameters<typeof TextEditor>[0],
  "label" | "language" | "value" | "onChange"
>): ReactNode {
  const [wasLine] = useState(() => isOneLine(editor.value));
  const isLine = wasLine && isOneLine(editor.value);
  return (
    <div id={id}>
      <TextEditor
        key={String(isLine)}
        {...editor}
        isLine={isLine}
        isChecked={faults.isChecked}
        {...(more === undefined ? {} : { more })}
        {...faults.at(id)}
      />
      {isLine ? null : more?.children}
    </div>
  );
}

/** A translation, into a language that none of `taken` is but its own. */
function TranslationFields({
  translation,
  taken,
  place,
  faults,
  onChange,
  onRemove,
}: {
  readonly translation: Translation;
  readonly taken: readonly string[];
  readonly place: Place;
  readonly faults: Faults;
  readonly onChange: (translation: Translation) => void;
  readonly onRemove: () => void;
}): ReactNode {
  const strings = questionStrings.useStrings();
  const words = strings.help;
  const { language, text } = translation;
  const languages = useLanguageOptions(language).filter(
    ({ value }) => value === language || !taken.includes(value),
  );
  const name =
    languages.find(({ value }) => value === language)?.label ?? language;
  return (
    <div className="staff-question-translation">
      <Select
        label={words.language}
        options={languages}
        value={language}
        onChange={(chosen) => {
          onChange({ language: chosen, text });
        }}
      />
      <HelpText
        id={place(language)}
        label={words.translationIn(name)}
        more={{
          name: strings.moreAbout(words.translationIn(name)),
          children: (
            <Button variant="text" onPress={onRemove}>
              {strings.remove}
            </Button>
          ),
        }}
        language={language}
        value={text}
        faults={faults}
        onChange={(changed) => {
          onChange({ language, text: changed });
        }}
      />
    </div>
  );
}

/** The translations of words in `language`. */
function Translations({
  translations,
  language,
  place,
  faults,
  onChange,
}: {
  readonly translations: readonly Translation[];
  readonly language: string;
  readonly place: Place;
  readonly faults: Faults;
  readonly onChange: (translations: readonly Translation[]) => void;
}): ReactNode {
  const { help: words, atMost } = questionStrings.useStrings();
  const ids = useFieldIds();
  const shown = useLanguage();
  const languages = useLanguageOptions(language);
  const [list, removeOne] = useRemoval<HTMLDivElement>();
  const taken = [language, ...translations.map((each) => each.language)];
  const next = [shown, ...languages.map(({ value }) => value)].find(
    (value) => !taken.includes(value),
  );
  return (
    <div
      ref={list}
      className="provatia-field"
      role="group"
      aria-labelledby={ids.control}
    >
      <span id={ids.control} className="provatia-field-label">
        {words.translations}
      </span>
      {translations.map((translation, index) => (
        <TranslationFields
          key={index}
          translation={translation}
          taken={taken}
          place={place}
          faults={faults}
          onChange={(changed) => {
            onChange(translations.with(index, changed));
          }}
          onRemove={() => {
            removeOne(() => {
              onChange(translations.toSpliced(index, 1));
            });
          }}
        />
      ))}
      <AddButtons
        full={
          translations.length < MAX_TRANSLATIONS
            ? undefined
            : atMost(MAX_TRANSLATIONS)
        }
        buttons={[
          {
            label: words.add,
            onPress: () => {
              // There are more languages than there may be translations.
              if (next !== undefined) {
                onChange([...translations, { language: next, text: "" }]);
              }
            },
          },
        ]}
      />
    </div>
  );
}

/** The video in which words are signed. */
function Signed({
  signed,
  place,
  faults,
  onChange,
}: {
  readonly signed: DraftHelp["signed"];
  readonly place: Place;
  readonly faults: Faults;
  readonly onChange: (signed: DraftHelp["signed"]) => void;
}): ReactNode {
  const words = questionStrings.useStrings();
  const { help, videos } = words;
  const ids = useFieldIds();
  const shown = useLanguage();
  const addressOf = useAddressOf();
  const address = signed && addressOf(signed.file);
  const at = place("signed");
  const options = signLanguageOptions(help.signLanguages, shown);
  const language = signed?.language ?? "";
  return (
    <div
      id={at}
      className="staff-question-beside"
      role="group"
      aria-labelledby={ids.control}
    >
      <span id={ids.control} className="provatia-field-label">
        {help.signed}
      </span>
      {address === undefined ? null : (
        <Film key={address} path={address} label={help.signed} />
      )}
      {signed === undefined ? null : (
        <Select
          label={help.signs}
          options={[
            // One that has no name here is named by its code.
            options.some(({ value }) => value === language)
              ? { value: "", label: help.noSigns }
              : { value: language, label: language || help.noSigns },
            ...options,
          ]}
          value={language}
          onChange={(chosen) => {
            onChange({ ...signed, language: chosen });
          }}
          {...faults.at(at)}
        />
      )}
      <StoredFile
        label={videos.choose}
        isChosen={signed !== undefined}
        accepts={[".mp4", "video/mp4"]}
        rule={videos.rule}
        onStore={(file) => {
          onChange({ file, language });
        }}
      />
      {signed === undefined ? null : (
        <div>
          <Button
            variant="text"
            onPress={() => {
              onChange(undefined);
            }}
          >
            {help.removeSigned}
          </Button>
        </div>
      )}
    </div>
  );
}

/** What stands for each of the words of `text` that have help. */
export function HelpWithWords({
  text,
  language,
  place,
  faults,
  handle,
  rowRef,
}: {
  readonly text: string;
  readonly language: string;
  readonly place: Place;
  readonly faults: Faults;
  /** What makes words of the text like the others again. */
  readonly handle: RefObject<PlacesHandle | null>;
  /** Takes the row of each, of which one just made has the focus. */
  readonly rowRef: (row: HTMLElement | null) => void;
}): ReactNode {
  const { help: words, picture } = questionStrings.useStrings();
  const ids = useFieldIds();
  const { aids, onChange } = useAids();
  const helped = placesOf(text, "help");
  /** What stands for the words that have the help `id`, in few words. */
  const summary = (id: string) => {
    const { explanation, signed } = helpOf(aids, id);
    const { length: count } = writtenTranslations(helpOf(aids, id));
    return helpFaults(aids, id, place).some(({ kind }) => kind === "help")
      ? { value: words.needs, isLacking: true }
      : {
          value: [
            isBlank(explanation) ? "" : words.explained,
            count === 0 ? "" : words.translated(count),
            signed === undefined ? "" : words.isSigned,
          ]
            .filter((each) => each !== "")
            .join(" \u00b7 "),
        };
  };
  return helped.length === 0 ? null : (
    <div role="group" aria-labelledby={ids.control}>
      <span id={ids.control} className="provatia-field-label">
        {words.title}
      </span>
      {helped.map(({ id, words: said }) => {
        const help = helpOf(aids, id);
        const at: Place = (name) => place(`help-${id}-${name}`);
        const change = (changed: Partial<DraftHelp>) => {
          onChange(withHelp(aids, id, { ...help, ...changed }));
        };
        return (
          <div key={id} ref={rowRef} id={place(`help-${id}`)}>
            <Details
              label={said === "" ? picture : said}
              refusal={undefined}
              {...summary(id)}
            >
              <p className="provatia-field-description">{words.purpose}</p>
              <HelpText
                id={at("explanation")}
                label={words.explanation}
                language={language}
                value={help.explanation}
                faults={faults}
                onChange={(explanation) => {
                  change({ explanation });
                }}
              />
              <Translations
                translations={help.translations}
                language={language}
                place={at}
                faults={faults}
                onChange={(translations) => {
                  change({ translations });
                }}
              />
              <Signed
                signed={help.signed}
                place={at}
                faults={faults}
                onChange={(signed) => {
                  change({ signed });
                }}
              />
              <div>
                <Button
                  variant="text"
                  onPress={() => {
                    handle.current?.unmake("help", id);
                  }}
                >
                  {words.unmake}
                </Button>
              </div>
            </Details>
          </div>
        );
      })}
    </div>
  );
}
