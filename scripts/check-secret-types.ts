/**
 * Fails when a type of a crate derives `Debug` and holds a secret as text or
 * bytes, which one `{:?}` of the type, or of a type around it, would write
 * to the log. A secret is told by its field's name, or by the type's where
 * the field has none, so one of another name goes unseen: a pass is no proof
 * that no secret can be written.
 */
import {
  type Finding,
  placeOf,
  report,
  type RepositoryFile,
  repositoryFiles,
} from "./lib/workspace.ts";

/** A type that derives `Debug`, whose fields are the first group. */
const DEBUGGED =
  /^#\[derive\([^)]*\bDebug\b[^)]*\)\]\n(?:#.*\n|\/\/.*\n)*(?:pub(?:\(.+?\))? )?(?:struct|enum) [^;{\n]*\{\n((?:[^}\n].*\n|\n)*)/gm;

/** A secret that derives `Debug` and names no field: its name is the first group. */
const NAMELESS =
  /^#\[derive\([^)]*\bDebug\b[^)]*\)\]\n(?:#.*\n|\/\/.*\n)*(?:pub(?:\(.+?\))? )?struct (\w*(?:Secret|Token|Password|SealingKey))\(/gm;

/** A field that holds a secret as it is, whose name is the first group. */
const SECRET =
  /^ +(?:pub(?:\(.+?\))? )?((?:\w+_)?(?:secret|token|password)|nonce|jwt|pem|access_code|(?:invitation|reset)_link): (?:Option<)?(?:&(?:'\w+ )?)?(?:String|str|Vec<u8>|\[u8)/gm;

/** The secrets of `file` that a derived `Debug` writes. */
export function secretFindings(file: RepositoryFile): Finding[] {
  const finding = (index: number, secret = ""): Finding => ({
    place: placeOf(file, index),
    message: `the derived Debug writes ${secret}: leave Debug out, or write it without the secret`,
  });
  return [
    ...Array.from(file.text.matchAll(DEBUGGED)).flatMap(
      ({ index, 0: type, 1: fields = "" }) =>
        Array.from(fields.matchAll(SECRET), (field) =>
          finding(index + type.indexOf(fields) + field.index, field[1]),
        ),
    ),
    ...Array.from(file.text.matchAll(NAMELESS), ({ index, 0: type, 1: name }) =>
      finding(index + type.lastIndexOf("\n") + 1, name),
    ),
  ];
}

if (import.meta.main) {
  report(
    repositoryFiles(/^crates\/[^/]+\/src\/.*\.rs$/).flatMap(secretFindings),
  );
}
