/**
 * Fails when an image or an action could change without a commit: an image
 * that a YAML file or a `Dockerfile` names without its digest, or a
 * third-party action named by anything but a commit. What the repository
 * builds needs neither. Fails too when Dependabot, which proposes the new
 * versions, does not read a file that names an image: it reads none of a
 * workflow.
 */
import { basename, dirname, join } from "node:path/posix";

import {
  type Finding,
  placeOf,
  read,
  report,
  type RepositoryFile,
  repositoryFiles,
} from "./lib/workspace.ts";

/** A name of an image or an action, which is the first group. */
const REFERENCE =
  /^\s*(?:(?:- )?(?:image|container|uses): |FROM )["']?([^\s"']+)/gm;

/**
 * A reference that names one content, a digest or a commit, or that names
 * what the repository builds: a path, or an image of its own.
 */
const FIXED = /@sha256:[0-9a-f]{64}$|@[0-9a-f]{40}$|^\.\/|^provatia-|^scratch$/;

/** The references of `file` that are not fixed. */
export function pinFindings(file: RepositoryFile): Finding[] {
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

/** The names of the files that Dependabot reads for each of its ecosystems. */
const IMAGE_FILES = {
  docker: /(docker|container)file/i,
  "docker-compose": /(docker-)?compose(-\w+)?(\.[\w-]+)?\.ya?ml/i,
};

/**
 * Those of `files` that name an image and that Dependabot does not read, by
 * their names or by the directories of `settings`, its configuration.
 */
export function unreadFiles(
  files: readonly RepositoryFile[],
  settings: string,
): Finding[] {
  const read = Object.entries(IMAGE_FILES).map(([ecosystem, name]) => {
    const [, directories = ""] =
      new RegExp(`: ${ecosystem}\\s+directories:\\s+\\[([^\\]]*)\\]`).exec(
        settings,
      ) ?? [];
    return { name, directories: directories.split(/[\s,]+/) };
  });
  return files
    .filter(
      ({ path, text }) =>
        text.includes("@sha256:") &&
        !read.some(
          ({ name, directories }) =>
            name.test(basename(path)) &&
            directories.includes(join("/", dirname(path))),
        ),
    )
    .map(({ path }) => ({
      place: path,
      message: "Dependabot does not read the images of this file",
    }));
}

if (import.meta.main) {
  const files = repositoryFiles(/\.ya?ml$|(?:^|\/)Dockerfile$/);
  report([
    ...files.flatMap(pinFindings),
    ...unreadFiles(files, read(".github/dependabot.yml")),
  ]);
}
