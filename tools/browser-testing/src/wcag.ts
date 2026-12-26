/**
 * The axe-core rules that test the criteria of WCAG 2.2 level AA, as
 * `specs/player/accessibility` "Conformance to WCAG 2.2 level AA" names
 * them, and what of a run of them fails a test: every failure, and every
 * result axe-core leaves undecided but those a package's tests accept.
 */
import type { Page } from "@playwright/test";
import axe, {
  type AxeResults,
  type CheckResult,
  type NodeResult,
} from "axe-core";

/** The tags of the rules. */
export const WCAG_TAGS = [
  "wcag2a",
  "wcag2aa",
  "wcag21a",
  "wcag21aa",
  "wcag22aa",
];

/**
 * A kind of result axe-core leaves undecided that a package's tests
 * accept: of the rule `rule`, for the reason axe-core gives by
 * `messageKey`, where it gives one; where `elements` is given, only of an
 * element of one of those names; and, where `part` is given, only on a
 * page that shows an element of that part, as the element overlapping
 * text; with `holds`, why the criterion holds there. Either is given with
 * the reason, or it would accept every undecided result of its elements or
 * pages.
 */
export type AcceptedIncomplete = {
  readonly rule: string;
  readonly holds: string;
} & (
  | {
      readonly messageKey?: string;
      readonly elements?: never;
      readonly part?: never;
    }
  | {
      readonly messageKey: string;
      readonly elements?: readonly string[];
      readonly part?: string;
    }
);

/**
 * What the rules say of `page`: axe-core runs in it and in each of its frames,
 * whose results it takes whatever their origin.
 */
export async function wcagResults(page: Page): Promise<AxeResults> {
  for (const frame of page.frames()) {
    await frame.evaluate(
      `${axe.source}; axe.configure({ allowedOrigins: ["<unsafe_all_origins>"] });`,
    );
  }
  // This runs in the page, whose own `axe` is what the line above left there.
  return page.evaluate((tags) => axe.run({ runOnly: tags }), WCAG_TAGS);
}

/**
 * The parts of the elements `page` shows, through every shadow root, as
 * `part` names them.
 */
export async function shownParts(page: Page): Promise<Set<string>> {
  return new Set(
    await page.evaluate(() => {
      const parts: string[] = [];
      const visit = (root: Document | ShadowRoot) => {
        for (const element of root.querySelectorAll("*")) {
          parts.push(...element.part);
          if (element.shadowRoot !== null) {
            visit(element.shadowRoot);
          }
        }
      };
      visit(document);
      return parts;
    }),
  );
}

/** A result of a run that fails a test. */
export interface WcagFinding {
  readonly rule: string;
  /** `violation` for a failure, `incomplete` for a result left undecided. */
  readonly outcome: "violation" | "incomplete";
  /** The elements of the result, each by its selectors, through shadow roots. */
  readonly targets: readonly string[];
}

/** The checks of `node`, of every kind. */
function checksOf(node: NodeResult): CheckResult[] {
  return [...node.any, ...node.all, ...node.none];
}

/** What axe-core says of a check, as far as the tests read it. */
interface Said {
  /** The reason it was left undecided for. */
  readonly messageKey?: string;
  /** The contrast of a text, 0 where axe-core could not measure it. */
  readonly contrastRatio?: number;
}

/** The name of the element of `node`, whose markup axe-core gives. */
function nameOf({ html }: NodeResult): string {
  return /^<([^\s/>]+)/.exec(html)?.[1] ?? "";
}

/**
 * Whether `accepted` holds `node`, left undecided by the rule `rule` on a
 * page that shows elements of the parts `parts`. A contrast that axe-core
 * measured and left undecided, as it does that of a single character, is
 * always too low.
 */
function isAccepted(
  accepted: readonly AcceptedIncomplete[],
  rule: string,
  node: NodeResult,
  parts: ReadonlySet<string>,
): boolean {
  return accepted.some(
    (each) =>
      each.rule === rule &&
      (each.elements === undefined || each.elements.includes(nameOf(node))) &&
      (each.part === undefined || parts.has(each.part)) &&
      checksOf(node).every((check) => {
        const said = check.data as Said | null;
        return (
          each.messageKey === undefined ||
          (said?.messageKey === each.messageKey && !said.contrastRatio)
        );
      }),
  );
}

/**
 * The results of `results` that fail a test, failures first, on a page
 * that shows elements of the parts `parts`, given the undecided results
 * the tests accept, `accepted`.
 */
export function wcagFindings(
  results: Pick<AxeResults, "violations" | "incomplete">,
  accepted: readonly AcceptedIncomplete[],
  parts: ReadonlySet<string> = new Set(),
): WcagFinding[] {
  return [
    ...results.violations.map((result) => ({
      rule: result.id,
      outcome: "violation" as const,
      targets: result.nodes.map((node) => JSON.stringify(node.target)),
    })),
    ...results.incomplete.flatMap((result) => {
      const left = result.nodes.filter(
        (node) => !isAccepted(accepted, result.id, node, parts),
      );
      return left.length === 0
        ? []
        : [
            {
              rule: result.id,
              outcome: "incomplete" as const,
              targets: left.map((node) => JSON.stringify(node.target)),
            },
          ];
    }),
  ];
}
