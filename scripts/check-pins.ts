/**
 * Fails when an image or an action could change without a commit: an image
 * that a YAML file, a `Dockerfile`, or `.actrc` names without its digest, or
 * a third-party action named by anything but a commit. What the
 * repository builds needs neither.
 */
import {
  type Finding,
  placeOf,
  report,
  type TrackedFile,
  trackedFiles,
} from "./lib/workspace.ts";

/** A name of an image or an action, which is the first group. */
const REFERENCE =
  /^\s*(?:(?:- )?(?:image|container|uses): |FROM |-P \S+=)["']?([^\s"']+)/gm;

/**
 * A reference that names one content, a digest or a commit, or that names
 * what the repository builds: a path, or an image of its own.
 */
const FIXED = /@sha256:[0-9a-f]{64}$|@[0-9a-f]{40}$|^\.\/|^provatia-|^scratch$/;

/** The references of `file` that are not fixed. */
export function pinFindings(file: TrackedFile): Finding[] {
  const stages = new Set(
    Array.from(file.text.matchAll(/^FROM .+ AS (\S+)/gm), ([, name]) => name),
  );
  return Array.from(file.text.matchAll(REFERENCE))
    .filter(([, name = ""]) => !FIXED.test(name) && !stages.has(name))
    .map(({ index, 0: line, 1: name = "" }) => ({
      place: placeOf(file, index + line.indexOf(name)),
      message: `${name} is not pinned`,
    }));
}

if (import.meta.main) {
  report(
    trackedFiles(/\.ya?ml$|(?:^|\/)Dockerfile$|^\.actrc$/).flatMap(pinFindings),
  );
}
