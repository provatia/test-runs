/** The answers that markers mark: essays, and what is spoken. */
import { isBlank } from "../words.ts";
import {
  type Asked,
  type Fault,
  heldFaults,
  isWithin,
  type Place,
  type Stated,
  whole,
} from "./asked.ts";

/** What the guide of `asked` lacks. */
function guideFaults({ guide }: Asked, place: Place): readonly Fault[] {
  return heldFaults(guide, place("guide"));
}

/** The member of the guide of `asked`, if it has one. */
function guideMember({ guide }: Asked): object {
  return isBlank(guide) ? {} : { guide };
}

/** What the essay of `asked` lacks. */
export function essayFaults(asked: Asked, place: Place): readonly Fault[] {
  const limits = [asked.leastWords, asked.greatestWords].map((text) =>
    text.trim() === "" ? undefined : (whole(text) ?? Number.NaN),
  );
  const [least = 0, greatest = Infinity] = limits;
  return [
    ...(least <= greatest && greatest > 0
      ? []
      : [{ kind: "words", at: place("words") } as const]),
    ...guideFaults(asked, place),
  ];
}

/** The members of the essay of `asked`, which is whole. */
export function essayMembers(asked: Asked): object {
  const least = whole(asked.leastWords);
  const greatest = whole(asked.greatestWords);
  return {
    ...(least ? { least_words: least } : {}),
    ...(greatest ? { greatest_words: greatest } : {}),
    ...guideMember(asked),
  };
}

/** What a draft holds of the essay of `question`. */
export function essayOf({
  least_words: least,
  greatest_words: greatest,
  guide,
}: Stated<"essay">): Partial<Asked> {
  return {
    leastWords: least?.toString() ?? "",
    greatestWords: greatest?.toString() ?? "",
    guide: guide ?? "",
  };
}

/** What the spoken answer of `asked` lacks. */
export function spokenFaults(asked: Asked, place: Place): readonly Fault[] {
  return [
    ...(isWithin(asked.prepareSeconds, 0, 600)
      ? []
      : [{ kind: "prepare", at: place("prepare") } as const]),
    ...(isWithin(asked.speakSeconds, 1, 600)
      ? []
      : [{ kind: "speak", at: place("speak") } as const]),
    ...guideFaults(asked, place),
  ];
}

/** The members of the spoken answer of `asked`, which is whole. */
export function spokenMembers(asked: Asked): object {
  return {
    prepare_seconds: whole(asked.prepareSeconds),
    speak_seconds: whole(asked.speakSeconds),
    ...(asked.beginEarly ? { begin_early: true } : {}),
    ...(asked.playback ? { playback: true } : {}),
    ...guideMember(asked),
  };
}

/** What a draft holds of the spoken answer of `question`. */
export function spokenOf({
  prepare_seconds: prepare,
  speak_seconds: speak,
  begin_early: beginEarly = false,
  playback = false,
  guide,
}: Stated<"spoken">): Partial<Asked> {
  return {
    prepareSeconds: prepare.toString(),
    speakSeconds: speak.toString(),
    beginEarly,
    playback,
    guide: guide ?? "",
  };
}
