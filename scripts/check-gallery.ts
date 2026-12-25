/**
 * Fails when a component has no entry in its package's gallery, when its
 * entry does not do exactly one of two things for each state that
 * `specs/player/design-system` "Component gallery" lists: show it, or say
 * why the component has no such state, and when a story has no screenshot,
 * which `scripts/test-gallery.sh` takes.
 *
 * An entry is a `gallery/*.stories.ts` or `.tsx` whose meta names its
 * `component`: a custom element by its name, or a React component that
 * `components/index.ts` of the staff interface exports. It shows a state by a
 * story named for it, `RightToLeft` for `right-to-left`, and gives the reasons
 * for the others in `parameters.absentStates`.
 */
import {
  type Finding,
  report,
  type TrackedFile,
  trackedFiles,
  trackedPaths,
} from "./lib/workspace.ts";

/** The states of `specs/player/design-system` "Component gallery". */
const STATES = [
  "default",
  "focused",
  "selected",
  "disabled",
  "invalid",
  "held",
  "held while the connection is lost",
  "saved",
  "refused",
  "read-only",
  "review",
  "right-to-left",
];

/** The sources of the components: the pages of an interface are none. */
const SOURCES =
  /^packages\/(?:player-components|player)\/src\/.+\.ts$|^packages\/staff-interface\/src\/components\/index\.ts$/;

/** The components `source` defines as elements, or exports for React. */
function componentsOf({ path, text }: TrackedFile): string[] {
  return path.endsWith("components/index.ts")
    ? Array.from(
        text.matchAll(/^export \{([^}]*)\}/gm),
        ([, names = ""]) => names.match(/(?<!type )\b[A-Z]\w*/g) ?? [],
      ).flat()
    : Array.from(
        text
          .replace(/\/\*[\s\S]*?\*\//g, "")
          .matchAll(/customElements\.define\(\s*"([^"]+)"/g),
        ([, name = ""]) => name,
      );
}

/** The name of the story that shows `state`. */
function storyOf(state: string): string {
  return state.replace(/(?:^|[ -])(\w)/g, (_, letter: string) =>
    letter.toUpperCase(),
  );
}

/** What the gallery `entries` lack of the components of `sources`. */
export function galleryFindings(
  sources: readonly TrackedFile[],
  entries: readonly TrackedFile[],
): Finding[] {
  return sources.flatMap((source) =>
    componentsOf(source).flatMap((component) => {
      const entry = entries.find(({ text }) =>
        new RegExp(`^  component: "?${component}"?,$`, "m").test(text),
      );
      if (entry === undefined) {
        return [
          { place: source.path, message: `${component} has no gallery entry` },
        ];
      }
      const [absent = ""] = /absentStates: \{[^}]*\}/.exec(entry.text) ?? [];
      return STATES.filter((state) => {
        const isShown = entry.text.includes(`export const ${storyOf(state)}:`);
        const isAbsent = new RegExp(`^\\s*"?${state}"?:\\s*\\S`, "m").test(
          absent,
        );
        return isShown === isAbsent;
      }).map((state) => ({
        place: entry.path,
        message: `${component}: the state "${state}" needs a story ${storyOf(state)} or a reason in absentStates, and not both`,
      }));
    }),
  );
}

/** `text` as Storybook writes it in the identifier of a story. */
function identifierOf(text: string): string {
  return text
    .replace(/([a-z0-9])([A-Z])/g, "$1-$2")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-");
}

/**
 * The stories of `entries` without a screenshot among `paths` in the light
 * variant, the one that every story is taken in.
 */
export function unpicturedStories(
  entries: readonly TrackedFile[],
  paths: readonly string[],
): Finding[] {
  const pictures = new Set(
    paths.flatMap(
      (path) => /\/gallery\/screenshots\/(.+)$/.exec(path)?.[1] ?? [],
    ),
  );
  return entries.flatMap(({ path, text }) => {
    const [, title = ""] = /^ {2}title: "([^"/]+\/[^"]+)",$/m.exec(text) ?? [];
    return Array.from(
      text.matchAll(/^export const (\w+): Story\b/gm),
      ([, name = ""]) =>
        `${identifierOf(title)}--${identifierOf(name)}--light.png`,
    )
      .filter((picture) => !pictures.has(picture))
      .map((picture) => ({
        place: path,
        message: `no screenshot ${picture}`,
      }));
  });
}

if (import.meta.main) {
  const entries = trackedFiles(/^packages\/[^/]+\/gallery\/.+\.stories\.tsx?$/);
  report([
    ...galleryFindings(trackedFiles(SOURCES), entries),
    ...unpicturedStories(entries, trackedPaths()),
  ]);
}
