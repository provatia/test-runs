/**
 * Why a request of a staff member did not succeed, as a screen shows it: in the
 * words of its locale, beside the field the API's answer names, or at the head
 * of the form, or the button of a long one, for what names none
 * (`specs/platform/staff-interface/actions` "Refusals are shown where they
 * apply").
 */
import type {
  Answer,
  ProblemCode,
  ProblemEntry,
} from "@provatia/platform-client";
import type { ReactNode } from "react";

import { Notice } from "../components/index.ts";
import { measuredAs } from "../in-place.ts";
import { isNamed } from "../language/named.ts";
import type { Strings } from "../locales/locale.ts";
import { useStrings } from "../locales/localization.tsx";

/** An answer that refused a request, or that never came. */
export type Refusal = Answer<unknown> & {
  readonly ok: false;
  /** Whether the request was not sent, since its file has changed. */
  readonly isFileChanged?: true;
  /** Whether it was not sent, since what the screen told has changed. */
  readonly isOvertaken?: true;
};

/**
 * What each field of a form must be, in the words of the locale, by the
 * JSON pointer under which the API names the field, `/entries/*` for any of a
 * list, or by the code of a
 * problem that concerns one field; by the code of any other problem, what a
 * screen says of it in the place of what every screen says; and, by
 * `changedAt`, what a field says that was changed by somebody else too.
 */
export type FieldRules = Readonly<Record<string, string>>;

/** The key of what the field `pointer` says of a change made meanwhile. */
export function changedAt(pointer: string): string {
  return `changed ${pointer}`;
}

/**
 * The problems whose detail names what the words of the locale cannot: the
 * feature a test uses, or the CAT engine and its section.
 */
const DETAILED: readonly ProblemCode[] = [
  "cat_engine_failed",
  "cat_engine_refused",
  "content_not_deliverable",
  "item_pool_mismatch",
];

/**
 * What the API says in English alone, since it names what the locale has no
 * words for, below a sentence of the locale on what to do with it.
 */
export function TechnicalDetails({
  children,
}: {
  readonly children: ReactNode;
}): ReactNode {
  const { technicalDetails } = useStrings();
  return (
    <>
      <p>{technicalDetails}</p>
      <div lang="en">{children}</div>
    </>
  );
}

/** The JSON pointer `pointer` of one of a list as that of each of it. */
function ofEach(pointer: string): string {
  return pointer.replace(/\/\d+$/u, "/*");
}

/** What `strings` say of the field `pointer`, which the screen does not show. */
function saidOf(pointer: string, { fields }: Strings): string | undefined {
  const each = ofEach(pointer);
  return isNamed(fields, each) ? fields[each] : undefined;
}

/** The entries of `refusal` that name a field of the request. */
function fieldEntries(
  refusal: Refusal | undefined,
): (ProblemEntry & { readonly field: string })[] {
  return (refusal?.problem?.errors ?? []).filter((entry) => "field" in entry);
}

/** The field that each problem of one field alone concerns. */
const FIELDS: Partial<Record<ProblemCode, string>> = {
  email_address_in_use: "/email_address",
  group_name_in_use: "/name",
  qti_identifier_in_use: "/qti_identifier",
  reference_in_use: "/reference",
};

/** Whether `refusal` names the field of the JSON pointer `pointer`. */
function names(refusal: Refusal | undefined, pointer: string): boolean {
  return fieldEntries(refusal).some((entry) => entry.field === pointer);
}

/**
 * What the API says, in English, of the field of the JSON pointer
 * `pointer`, for a group of fields whose rule does not say it all.
 */
export function detailsAt(
  refusal: Refusal | undefined,
  pointer: string,
): readonly string[] {
  return fieldEntries(refusal)
    .filter((entry) => entry.field === pointer)
    .map((entry) => entry.detail);
}

/**
 * The property that shows a control's error: the rule of `rules` for the
 * field `pointer` when `refusal` names it, or for its problem when that
 * concerns the field; else `changed`, what is said of a change of it made
 * meanwhile, as `useEntered` gives it.
 */
export function errorAt(
  refusal: Refusal | undefined,
  rules: FieldRules,
  pointer: string,
  changed: string | undefined = rules[changedAt(pointer)],
): { readonly errorMessage?: string } {
  const code = refusal?.problem?.code;
  const rule =
    code !== undefined && FIELDS[code] === pointer
      ? rules[code]
      : names(refusal, pointer)
        ? rules[pointer]
        : changed;
  return rule === undefined ? {} : { errorMessage: rule };
}

/** What `refusal` says as a whole, in the words of `strings`. */
function summary(refusal: Refusal, strings: Strings): string {
  if (refusal.isFileChanged === true) {
    return strings.fileChanged;
  }
  if (refusal.isOvertaken === true) {
    return strings.changedSince;
  }
  if (refusal.problem === undefined) {
    // The proxy in front of the platform answers without a problem, and so is
    // a path refused that is not sent. A file that did not arrive whole has the
    // status of its success.
    const { status } = refusal;
    return status === 0
      ? strings.unavailable
      : status < 400
        ? strings.fileCutShort
        : status === 404
          ? strings.problems.not_found
          : status === 429
            ? strings.tooManyRequests
            : status >= 500
              ? strings.problems.temporarily_unavailable
              : strings.refused;
  }
  const { problems } = strings;
  const { code } = refusal.problem;
  return isNamed(problems, code) ? problems[code] : strings.refused;
}

const refusalRef = measuredAs("--staff-refusal");

/**
 * What is said of a row of a list, which stays in view as the list is scrolled,
 * since the button pressed may be far below it.
 */
export function OfRows({
  children,
}: {
  readonly children: ReactNode;
}): ReactNode {
  return (
    <div ref={refusalRef} className="staff-refusal-of-rows">
      {children}
    </div>
  );
}

/**
 * Why what several fields hold together is refused, such as a section
 * without items, where they are: it takes the focus as a refused field
 * does.
 */
export function RefusedGroup({
  children,
}: {
  readonly children: ReactNode;
}): ReactNode {
  return (
    <div data-refused="" tabIndex={-1}>
      <Notice tone="error">{children}</Notice>
    </div>
  );
}

/**
 * The notice of `refusal` as a whole, or nothing when there is none. It says
 * what is wrong with a field of no rule in `rules`, since no field shows it.
 */
export function RefusalNotice({
  refusal,
  rules = {},
  isAlone = false,
  isOfRows = false,
}: {
  readonly refusal: Refusal | undefined;
  readonly rules?: FieldRules;
  /** Whether no field shows its rule, so that the notice gives it. */
  readonly isAlone?: boolean;
  /** Whether a press in a row of the list below it was refused. */
  readonly isOfRows?: boolean;
}): ReactNode {
  const strings = useStrings();
  if (refusal === undefined) {
    return null;
  }
  const elsewhere = fieldEntries(refusal)
    .filter(
      ({ field }) =>
        !Object.hasOwn(rules, field) && !Object.hasOwn(rules, ofEach(field)),
    )
    .map((entry) => ({ ...entry, said: saidOf(entry.field, strings) }));
  const said = new Set(elsewhere.flatMap((entry) => entry.said ?? []));
  const unsaid = elsewhere.filter((entry) => entry.said === undefined);
  const broken = isAlone
    ? Object.keys(rules).filter((pointer) => names(refusal, pointer))
    : [];
  const { problem } = refusal;
  const isAtField =
    problem !== undefined &&
    FIELDS[problem.code] !== undefined &&
    Object.hasOwn(rules, problem.code);
  // A package or a file is refused for its faults, which the screen lists,
  // or as a whole, as a package that is no ZIP archive is, for what the
  // detail says.
  const hasDetail =
    problem !== undefined &&
    (DETAILED.includes(problem.code) ||
      !Object.hasOwn({ ...strings.problems, ...rules }, problem.code) ||
      (["invalid_content", "invalid_request"].includes(problem.code) &&
        (problem.errors ?? []).length === 0));
  const notice = (
    <Notice tone="error">
      <div>
        <p>
          {isAtField
            ? strings.problems.invalid_request
            : ((problem && rules[problem.code]) ?? summary(refusal, strings))}
        </p>
        {[...broken.map((pointer) => rules[pointer]), ...said].map((rule) => (
          <p key={rule}>{rule}</p>
        ))}
        {!hasDetail && unsaid.length === 0 ? null : (
          <TechnicalDetails>
            {hasDetail ? <p>{problem.detail}</p> : null}
            {unsaid.length === 0 ? null : (
              <ul>
                {unsaid.map((entry) => (
                  <li key={`${entry.field} ${entry.detail}`}>
                    <code>{entry.field}</code> {entry.detail}
                  </li>
                ))}
              </ul>
            )}
          </TechnicalDetails>
        )}
      </div>
    </Notice>
  );
  return isOfRows ? <OfRows>{notice}</OfRows> : notice;
}
