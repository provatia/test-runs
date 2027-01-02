/**
 * What an import asks where the package gives other content the names of what
 * is here (`specs/platform/staff-interface/questions` "Package of names that
 * are in use"): the first of both, side by side, and whether they are the same
 * questions, or others, which a name of the package keeps apart.
 */
import type {
  IdentifierInUse,
  IdentifiersInUse,
} from "@provatia/platform-client";
import type { ReactNode } from "react";

import { RadioGroup, Table, TextField } from "../../components/index.ts";
import { useStrings } from "../../locales/localization.tsx";
import { itemBankStrings } from "../../locales/part-strings.ts";
import { Link } from "../../navigation/routing.tsx";

/** How many of them are shown, by which the packages are told apart. */
const LISTED = 10;

/** What the content of a package is to what is here under the same names. */
export interface Relation {
  /** Whether it is the same content, or `undefined` until that is said. */
  readonly isSame: boolean | undefined;
  /** What keeps it apart where it is not. */
  readonly name: string;
}

/** `name` of what may stand in a QTI identifier, and nothing else. */
export function asIdentifier(name: string): string {
  const word = name
    .normalize()
    .replaceAll(/[^\p{L}\p{Nd}._]+/gu, "-")
    .replaceAll(/^-|-$/gu, "");
  return word === "" || /^[\p{L}_]/u.test(word) ? word : `_${word}`;
}

/** Whether both of a pair have one title, such as the number of a question. */
function isTitledAlike(pair: IdentifierInUse): boolean {
  return pair.title === pair.content_title;
}

export function SameNames({
  inUse: { count, documents },
  takenName,
  relation,
  errorMessage,
  onChange,
}: {
  readonly inUse: IdentifiersInUse;
  /** The name of the package under which they are in use, or `""`. */
  readonly takenName: string;
  readonly relation: Relation;
  /** What is wrong with the name. */
  readonly errorMessage: string | undefined;
  readonly onChange: (relation: Relation) => void;
}): ReactNode {
  const strings = useStrings();
  const { sameNames: words } = itemBankStrings.useStrings().itemBank;
  const { isSame, name } = relation;
  const listed = [
    ...documents.filter((pair) => !isTitledAlike(pair)),
    ...documents.filter(isTitledAlike),
  ].slice(0, LISTED);
  return (
    <>
      <p>
        {[
          words.inUse(count),
          ...(listed.every(isTitledAlike) ? [words.titledAlike] : []),
          words.opensBeside,
        ].join(" ")}
      </p>
      <Table<IdentifierInUse>
        label={words.pairs}
        columns={[
          {
            id: "name",
            name: words.identifier,
            isRowHeader: true,
            cell: (pair) => <code>{pair.qti_identifier}</code>,
          },
          { id: "package", name: words.inPackage, cell: (pair) => pair.title },
          {
            id: "here",
            name: words.here,
            cell: (pair) => (
              <Link
                to={`/item-bank/${pair.content}/versions/${String(pair.version)}`}
                isBeside
              >
                {pair.content_title},{" "}
                {strings.content.versionNumber(pair.version)}
              </Link>
            ),
          },
        ]}
        rows={listed}
        rowKey={(pair) => pair.content}
      />
      {count > LISTED ? <p>{words.more(count - LISTED)}</p> : null}
      <RadioGroup<"same" | "others">
        label={words.question}
        options={[
          {
            value: "same",
            label: words.same,
            description: words.sameDescription,
          },
          {
            value: "others",
            label: words.others,
            description: words.othersDescription,
          },
        ]}
        value={isSame === undefined ? undefined : isSame ? "same" : "others"}
        onChange={(chosen) => onChange({ name, isSame: chosen === "same" })}
        {...(isSame === undefined
          ? { errorMessage: words.notYet(count, takenName) }
          : {})}
      />
      {isSame === false ? (
        <TextField
          label={words.name}
          description={words.nameDescription}
          name="name"
          autoComplete="off"
          isRequired
          value={name}
          onChange={(entered) => onChange({ isSame, name: entered })}
          {...(errorMessage === undefined ? {} : { errorMessage })}
        />
      ) : null}
    </>
  );
}
