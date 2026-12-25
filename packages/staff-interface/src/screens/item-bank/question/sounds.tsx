/**
 * The sounds of a text: each heard here, with what stands for it, and, in a
 * question, how candidates play it.
 */
import type { PlayedSound, Sound } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { Checkbox, Select } from "../../../components/index.ts";
import { Details } from "../../../forms/form.tsx";
import { questionStrings } from "../../../locales/question/strings.ts";
import { Recording } from "../../../shown/recording.tsx";
import type { Place } from "./answers/asked.ts";
import type { Faults } from "./faults.ts";
import { useAddressOf } from "./files.tsx";
import { TextEditor } from "./text/text-editor.tsx";

/** The most plays the API lets a sound be limited to. */
const MAX_PLAYS = 10;

/** The value of the choice of no limit. */
const WITHOUT_LIMIT = "0";

/** `sound` without what it states as `names`. */
function without<Each extends object, Name extends keyof Each>(
  sound: Each,
  ...names: readonly Name[]
): Omit<Each, Name> {
  return Object.fromEntries(
    Object.entries(sound).filter(([name]) => !names.includes(name as Name)),
  ) as Omit<Each, Name>;
}

/** How candidates play `sound`. */
function Playing({
  sound,
  onChange,
}: {
  readonly sound: PlayedSound;
  readonly onChange: (sound: PlayedSound) => void;
}): ReactNode {
  const words = questionStrings.useStrings().sounds;
  const { plays, starts_by_itself: starts, repeats_by_itself: repeats } = sound;
  return (
    <Details
      label={words.playing}
      value={plays === undefined ? words.asOften : words.times(plays)}
      refusal={undefined}
    >
      <Select
        label={words.plays}
        value={plays?.toString() ?? WITHOUT_LIMIT}
        options={[
          { value: WITHOUT_LIMIT, label: words.asOften },
          ...Array.from({ length: MAX_PLAYS }, (_, index) => ({
            value: String(index + 1),
            label: words.times(index + 1),
          })),
        ]}
        onChange={(chosen) => {
          onChange(
            chosen === WITHOUT_LIMIT
              ? without(sound, "plays")
              : { ...sound, plays: Number(chosen) },
          );
        }}
      />
      <Checkbox
        label={words.starts}
        isSelected={starts === true}
        onChange={(isSelected) => {
          onChange({ ...sound, starts_by_itself: isSelected });
        }}
      />
      <Checkbox
        label={words.repeats}
        isSelected={repeats === true}
        onChange={(isSelected) => {
          onChange({ ...sound, repeats_by_itself: isSelected });
        }}
      />
    </Details>
  );
}

/** The sounds `sounds` of a text in `language`. */
export function Sounds<Each extends Sound>({
  sounds,
  language,
  arePlayed,
  place,
  faults,
  onChange,
}: {
  readonly sounds: readonly Each[];
  readonly language: string;
  /** Whether it is stated how candidates play them. */
  readonly arePlayed: boolean;
  readonly place: Place;
  readonly faults: Faults;
  readonly onChange: (sounds: readonly Each[]) => void;
}): ReactNode {
  const words = questionStrings.useStrings().sounds;
  const addressOf = useAddressOf();
  return sounds.map((sound, index) => {
    const { file, transcript, tests_listening: isTested = false } = sound;
    const name = words.sound(index + 1, sounds.length);
    const address = addressOf(file);
    const at = place(`sound-${String(index)}`);
    const change = (changed: Each) => {
      onChange(sounds.with(index, changed));
    };
    return (
      <fieldset key={file} id={at} className="staff-question-beside">
        <legend className="provatia-field-label">{name}</legend>
        {address === undefined ? null : (
          <Recording path={address} label={name} />
        )}
        {isTested ? null : (
          <TextEditor
            label={words.transcript}
            description={words.transcriptDescription}
            language={language}
            value={transcript ?? ""}
            onChange={(text) => {
              change({ ...sound, transcript: text });
            }}
            {...faults.at(at)}
          />
        )}
        <Checkbox
          label={words.testsListening}
          description={words.testsListeningDescription}
          isSelected={isTested}
          onChange={(isSelected) => {
            const others = without(sound, "transcript", "tests_listening");
            change(
              (isSelected
                ? { ...others, tests_listening: true }
                : others) as Each,
            );
          }}
        />
        {arePlayed ? (
          <Playing
            sound={sound}
            onChange={(changed) => {
              change(changed as Each);
            }}
          />
        ) : null}
      </fieldset>
    );
  });
}
