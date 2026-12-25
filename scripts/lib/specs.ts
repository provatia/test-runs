/** The specs of `openspec/`, as the checks read them. */
import type { TrackedFile } from "./workspace.ts";

/** A spec of the main specs or of an active change; its name is the group. */
export const SPEC_FILE =
  /^openspec\/(?:specs|changes\/(?!archive\/)[^/]+\/specs)\/(.+)\/spec\.md$/;

/**
 * The titles of every `kind` of `specs`, each as `<spec>#<title>`, with the
 * spec's directory under `specs/`.
 */
export function titlesOf(
  kind: "Requirement" | "Scenario",
  specs: readonly TrackedFile[],
): Set<string> {
  return new Set(
    specs.flatMap(({ path, text }) =>
      Array.from(
        text.matchAll(new RegExp(`^###+ ${kind}: (.+?)\\s*$`, "gm")),
        ([, title = ""]) => `${SPEC_FILE.exec(path)?.[1] ?? ""}#${title}`,
      ),
    ),
  );
}
