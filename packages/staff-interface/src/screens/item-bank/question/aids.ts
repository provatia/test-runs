/**
 * What stands for the words and the videos of a question or a passage: help
 * that some candidates are offered, and captions.
 */
import type { Passage } from "@provatia/platform-client";

import type { Fault, Place } from "./answers/asked.ts";
import {
  filesIn,
  hasUndescribed,
  isBlank,
  markedPlacesOf,
  rootOf,
} from "./words.ts";

/** Help with words, as the API takes it. */
type Help = NonNullable<Passage["help"]>[number];

/**
 * A video of a text, with its captions, or that nothing is said in it, beside
 * which captions are kept for an author who thinks again.
 */
export type DraftVideo = NonNullable<Passage["videos"]>[number];

/** The words of a text in another language. */
export type Translation = NonNullable<Help["translations"]>[number];

/** Help with words of a text, as it is written. */
export interface DraftHelp {
  /** What they mean, as markup; empty for none. */
  readonly explanation: string;
  /** Each in a language of its own, one that is empty being left out. */
  readonly translations: readonly Translation[];
  /** A video of them signed, whose language is empty until it is chosen. */
  readonly signed?: Help["signed"] | undefined;
}

/** What stands for words and videos, in whatever text they are. */
export interface Aids {
  /**
   * The help by its `id`. That of words deleted from a text stays here, and
   * is as it was where the deletion is undone.
   */
  readonly help: Readonly<Record<string, DraftHelp>>;
  readonly videos: readonly DraftVideo[];
}

/** The aids of a question that has none yet. */
export const NO_AIDS: Aids = { help: {}, videos: [] };

/** Help that is not written yet. */
const NO_HELP: DraftHelp = { explanation: "", translations: [] };

/** The help `id` of `aids`. */
export function helpOf({ help }: Aids, id: string): DraftHelp {
  return help[id] ?? NO_HELP;
}

/** `aids` with `changed` as the help `id`. */
export function withHelp(aids: Aids, id: string, changed: DraftHelp): Aids {
  return { ...aids, help: { ...aids.help, [id]: changed } };
}

/** The videos that `text` shows, each with what `aids` state of it. */
export function videosOf(text: string, aids: Aids): readonly DraftVideo[] {
  return filesIn(text, "video").map(
    (file) => aids.videos.find((video) => video.file === file) ?? { file },
  );
}

/** `aids` with `changed` as what stands for the video it names. */
export function withVideo(aids: Aids, changed: DraftVideo): Aids {
  const others = aids.videos.filter(({ file }) => file !== changed.file);
  return { ...aids, videos: [...others, changed] };
}

/** The aids of a question or a passage that states `help` and `videos`. */
export function aidsOf({
  help = [],
  videos = [],
}: Pick<Passage, "help" | "videos">): Aids {
  return {
    help: Object.fromEntries(
      help.map(({ id, explanation = "", translations = [], signed }) => [
        id,
        { explanation, translations, ...(signed && { signed }) },
      ]),
    ),
    videos,
  };
}

/** The translations of `help` that are written. */
export function writtenTranslations({
  translations,
}: DraftHelp): readonly Translation[] {
  return translations.filter(({ text }) => !isBlank(text));
}

/** What the help `id` of `aids` lacks. */
export function helpFaults(
  aids: Aids,
  id: string,
  place: Place,
): readonly Fault[] {
  const help = helpOf(aids, id);
  const { explanation, signed } = help;
  const translations = writtenTranslations(help);
  const at = (name: string) => place(`help-${id}-${name}`);
  const faults: Fault[] = [];
  if (hasUndescribed(explanation)) {
    faults.push({ kind: "description", at: at("explanation") });
  }
  for (const { language, text } of translations) {
    if (hasUndescribed(text)) {
      faults.push({ kind: "description", at: at(language) });
    }
  }
  if (signed?.language === "") {
    faults.push({ kind: "signs", at: at("signed") });
  }
  if (
    isBlank(explanation) &&
    translations.length === 0 &&
    signed === undefined
  ) {
    faults.push({ kind: "help", at: at("explanation") });
  }
  return faults;
}

/** What the `aids` of `text` lack. */
export function aidFaults(
  text: string,
  aids: Aids,
  place: Place,
): readonly Fault[] {
  return [
    ...videosOf(text, aids).flatMap(
      ({ captions, says_nothing: saysNothing }, index): readonly Fault[] =>
        captions === undefined && saysNothing !== true
          ? [{ kind: "captions", at: place(`video-${String(index)}`) }]
          : [],
    ),
    ...markedPlacesOf(text, "help").flatMap(({ id }) =>
      helpFaults(aids, id, place),
    ),
  ];
}

/** The markup of every text that `stated`, a part of a request, holds. */
function textsIn(stated: unknown): readonly string[] {
  if (typeof stated === "string") {
    return stated.includes("<") ? [stated] : [];
  }
  return typeof stated === "object" && stated !== null
    ? Object.values(stated).flatMap(textsIn)
    : [];
}

/**
 * The members of the `aids` of the words and the videos that a text of
 * `stated`, a question or a passage, still has.
 */
export function aidMembers(
  stated: object,
  aids: Aids,
): Pick<Passage, "help" | "videos"> {
  const texts = textsIn(stated);
  const names = new Set(
    texts.flatMap((text) => markedPlacesOf(text, "help").map(({ id }) => id)),
  );
  const files = new Set(texts.flatMap((text) => filesIn(text, "video")));
  const videos = aids.videos
    .filter(({ file }) => files.has(file))
    .map((video): DraftVideo =>
      video.says_nothing === true
        ? { file: video.file, says_nothing: true }
        : video,
    );
  const help = Object.keys(aids.help)
    .filter((id) => names.has(id))
    .map((id): Help => {
      const each = helpOf(aids, id);
      const translations = writtenTranslations(each);
      return {
        id,
        ...(isBlank(each.explanation) ? {} : { explanation: each.explanation }),
        ...(translations.length === 0 ? {} : { translations }),
        ...(each.signed && { signed: each.signed }),
      };
    });
  return {
    ...(help.length === 0 ? {} : { help }),
    ...(videos.length === 0 ? {} : { videos }),
  };
}

/** Whether `text` stands in one line, as most help does. */
export function isOneLine(text: string): boolean {
  return (
    rootOf(text).querySelector("p, ul, ol, table, div, blockquote, pre, dl") ===
    null
  );
}
