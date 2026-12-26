/**
 * The rendering fixtures of the conformance suite, as
 * `conformance/schemas/rendering-fixture.schema.json` defines them, and what
 * each gives the player to show, as a delivery system would.
 */
import type {
  CatalogCard,
  ItemView,
  QtiValue,
  ResponseConstraint,
  ResponseId,
  Supports,
} from "@provatia/kernel-client";
import type { Action } from "@provatia/player-testing/fixture-actions";

import { FIXTURES_PATH, KERNEL_ORIGIN } from "../portable-custom/origins.ts";

/** Something the player must show, and what must hold of it. */
export interface Observation {
  readonly text?: string;
  readonly role?: string;
  readonly name?: string;
  readonly description?: string;
  readonly control?: "choice" | "play" | "rewind";
  readonly media?: "audio" | "video";
  readonly id?: string;
  readonly within?: { readonly interaction: string; readonly choice?: string };
  readonly level?: number;
  readonly characters?: number;
  readonly lines?: number;
  readonly value?: string;
  readonly language?: string;
  readonly direction?: "ltr" | "rtl";
  readonly style?: Readonly<Record<string, string>>;
  readonly attributes?: Readonly<Record<string, string | null>>;
  readonly above?: string;
  readonly beside?: string;
  readonly after?: string;
  readonly container?: { readonly with: string; readonly width: number };
  readonly at?: readonly [number, number];
  readonly block?: true;
  readonly modal?: true;
  readonly monospace?: true;
  readonly source?: string;
  readonly playing?: true;
  readonly controls?: true;
  readonly captions?: readonly string[];
  readonly showing?: string;
  readonly magnified?: number;
  readonly recolored?: true;
  readonly background?: string;
  readonly lightOnDark?: true;
  readonly lineHeight?: number;
  readonly fontSizeOf?: string;
  readonly highlight?: string;
}

/** Test feedback of a fixture's test, by its attributes. */
interface TestFeedbackAttributes {
  readonly access: string;
  readonly outcome: string;
  readonly identifier: string;
}

/** A rendering fixture. */
export interface RenderingFixture {
  readonly title: string;
  readonly subject: {
    readonly item?: string;
    readonly test?: string;
    readonly pnp?: string;
    readonly responses?: Readonly<Record<string, QtiValue>>;
    readonly review?: true;
    readonly refusal?: Readonly<Record<string, readonly string[]>>;
    readonly testFeedback?: readonly TestFeedbackAttributes[];
  };
  readonly host?: string;
  readonly viewportWidth?: number;
  readonly actions?: readonly Action[];
  readonly expect: {
    readonly responses?: Readonly<Record<string, QtiValue>>;
    readonly drawn?: readonly string[];
    readonly submitted?: boolean;
    readonly spoken?: readonly string[];
    readonly unspoken?: readonly string[];
    readonly shown?: readonly Observation[];
    readonly hidden?: readonly Observation[];
  };
}

/** What the player is given to show, as the kernel's item view gives it. */
export interface Presentation {
  /** The item's markup, if the fixture shows an item. */
  readonly markup: string | undefined;
  /** The shared stimuli the item references. */
  readonly stimuli: ItemView["stimuli"];
  /** The rubric blocks for candidates that apply at the item's reference. */
  readonly rubricBlocks: readonly string[];
  /** The test feedback the player shows, each as XML. */
  readonly testFeedback: readonly string[];
  /** What the item view gives each portable custom interaction of the item. */
  readonly portableCustomInteractions: ItemView["portable_custom_interactions"];
  /**
   * The constraints the kernel names of each response when it refuses the
   * item's submission, by response identifier.
   */
  readonly brokenConstraints: Readonly<
    Record<ResponseId, readonly ResponseConstraint[]>
  >;
  /**
   * The candidate's PNP document, as XML text, if the fixture gives one,
   * with the supports its sets name, as the kernel gives them.
   */
  readonly pnp:
    | {
        readonly document: string;
        readonly supports: Supports;
        /** Whether it grants breaks. */
        readonly grantsBreaks: boolean;
      }
    | undefined;
  /**
   * The catalog cards of the item and its stimuli that the candidate's
   * PNP document selects, as the kernel selects them.
   */
  readonly catalogCards: readonly CatalogCard[];
  /**
   * The URL the fixture's documents are served under, against which the
   * references of their content resolve.
   */
  readonly base: string;
}

/** The directory of the rendering fixtures, relative to this file. */
const ROOT = "../../../../conformance/fixtures/rendering/";

/**
 * The kernel's code of the constraint each attribute of QTI a refusal of a
 * fixture names declares; `required` is that of a gap.
 */
const CONSTRAINTS: Readonly<Record<string, ResponseConstraint>> = {
  "min-choices": "min_choices",
  "max-choices": "max_choices",
  "min-associations": "min_associations",
  "max-associations": "max_associations",
  "match-min": "match_min",
  "match-max": "match_max",
  required: "required_gap",
  "min-strings": "min_strings",
  "max-strings": "max_strings",
  "pattern-mask": "pattern_mask",
  "min-plays": "min_plays",
};

/** The rendering fixtures, by path. */
const FIXTURES = import.meta.glob<RenderingFixture>(
  "../../../../conformance/fixtures/rendering/**/fixture.json",
  { eager: true, import: "default" },
);

/** The QTI documents of the rendering fixtures, by path. */
const DOCUMENTS = import.meta.glob<string>(
  "../../../../conformance/fixtures/rendering/**/*.xml",
  { eager: true, query: "?raw", import: "default" },
);

/** The URL each file of the rendering fixtures is served at, by path. */
const URLS = import.meta.glob<string>(
  "../../../../conformance/fixtures/rendering/**/*",
  { eager: true, query: "?url", import: "default" },
);

/**
 * The module resolution files of the rendering fixtures, by path: JSON,
 * under the names ending in `.js` that section 3.7.12 of the QTI 3 Best
 * Practices and Implementation Guide gives them.
 */
const RESOLUTION_FILES = import.meta.glob<string>(
  "../../../../conformance/fixtures/rendering/**/modules/*module_resolution.js",
  { eager: true, query: "?raw", import: "default" },
);

/** A rendering fixture and its identifier, such as `rendering/choice/max-choices`. */
export interface IdentifiedFixture {
  readonly id: string;
  readonly fixture: RenderingFixture;
}

/** Every rendering fixture, in order of identifier. */
export const RENDERING_FIXTURES: readonly IdentifiedFixture[] = Object.entries(
  FIXTURES,
)
  .map(([path, fixture]) => ({
    id: `rendering/${path.slice(ROOT.length, path.lastIndexOf("/"))}`,
    fixture,
  }))
  .sort((first, second) => first.id.localeCompare(second.id));

/**
 * The path below `ROOT` of the file at `path`, relative to the directory of
 * the fixture `id`. A URL stands for the fixtures directory, so that the
 * path resolves as a relative reference does.
 */
function fixturePath(id: string, path: string): string {
  const { pathname } = new URL(path, `https://fixtures/${id}/`);
  return ROOT + pathname.slice("/rendering/".length);
}

/** The text of the document at `path`, relative to the fixture `id`. */
function documentText(id: string, path: string): string {
  const text = DOCUMENTS[fixturePath(id, path)];
  if (text === undefined) {
    throw new Error(`${id} names ${path}, which is not among its documents`);
  }
  return text;
}

/** The document element of the XML document `text`. */
function parsed(text: string): Element {
  return new DOMParser().parseFromString(text, "application/xml")
    .documentElement;
}

/**
 * The document `text` as the delivery system gives it to the player:
 * without its catalogs, whose cards reach the player apart.
 */
function withoutCatalogs(text: string): string {
  const document = new DOMParser().parseFromString(text, "application/xml");
  for (const catalogs of [...document.documentElement.children].filter(
    (child) => child.localName === "qti-catalog-info",
  )) {
    catalogs.remove();
  }
  return new XMLSerializer().serializeToString(document);
}

/** The children of `element` named `name`. */
function childrenNamed(element: Element, name: string): Element[] {
  return [...element.children].filter((child) => child.localName === name);
}

/**
 * The supports `document`, a PNP document, names, each by the name of its
 * element, or `ext:` and the local name of an element of another namespace,
 * as the kernel gives them (`specs/qti/content-inspection` "Supports of a
 * PNP document").
 */
function supportsOf(document: Element): Supports {
  const names = (elements: Iterable<Element>) =>
    [...elements].map((support) =>
      support.namespaceURI === document.namespaceURI
        ? support.localName
        : `ext:${support.localName}`,
    );
  const [activated = [], optional = [], prohibited = []] = [
    "activate-at-initialization-set",
    "activate-as-option-set",
    "prohibit-set",
  ].map((set) =>
    names(
      childrenNamed(document, set).flatMap(({ children }) => [...children]),
    ),
  );
  const assigned = names(document.children).filter(
    (name) => !name.endsWith("-set") && !optional.includes(name),
  );
  const allowed = (supports: readonly string[]) =>
    supports.filter((support) => !prohibited.includes(support));
  return {
    active: allowed([...new Set([...assigned, ...activated])]),
    offered: allowed(optional),
    prohibited,
  };
}

/** Whether `document`, a PNP document, grants breaks. */
function grantsBreaks(document: Element): boolean {
  return childrenNamed(document, "environment")
    .flatMap((environment) => childrenNamed(environment, "breaks"))
    .some((breaks) => breaks.textContent.trim() === "true");
}

/**
 * The catalog cards of `markup`, a QTI document, of a support of
 * `supports` active or offered, each naming `document`, as the kernel
 * selects them.
 */
function cardsOf(
  markup: string,
  supports: Supports,
  document: CatalogCard["document"],
): CatalogCard[] {
  const selected = new Set([...supports.active, ...supports.offered]);
  const serializer = new XMLSerializer();
  return [...parsed(markup).getElementsByTagName("qti-catalog")].flatMap(
    (catalog) =>
      [...catalog.children]
        .filter((card) => selected.has(card.getAttribute("support") ?? ""))
        .map((card) => ({
          document,
          catalog: catalog.getAttribute("id") ?? "",
          card: serializer.serializeToString(card),
        })),
  );
}

/**
 * The shared stimuli the item at `path` of the fixture `id` references, by
 * the identifier of each reference, with the markup of the stimulus its
 * `href` names, resolved against the item's path.
 */
function stimuliOf(id: string, path: string): ItemView["stimuli"] {
  return childrenNamed(
    parsed(documentText(id, path)),
    "qti-assessment-stimulus-ref",
  ).map((reference) => ({
    identifier: reference.getAttribute("identifier") ?? "",
    markup: withoutCatalogs(
      documentText(
        id,
        new URL(
          reference.getAttribute("href") ?? "",
          `https://fixtures/${path}`,
        ).pathname.slice(1),
      ),
    ),
  }));
}

/**
 * The rubric blocks whose `view` includes `candidate` of the test at
 * `test` and of the test part and the sections that enclose its reference
 * to the item at `item`, outermost first, each as XML.
 */
function rubricBlocksOf(id: string, test: string, item: string): string[] {
  const testElement = parsed(documentText(id, test));
  const reference = [
    ...testElement.getElementsByTagName("qti-assessment-item-ref"),
  ].find(
    (candidate) =>
      new URL(candidate.getAttribute("href") ?? "", `https://fixtures/${test}`)
        .pathname === new URL(item, "https://fixtures/").pathname,
  );
  if (reference === undefined) {
    throw new Error(`${id}: ${test} holds no reference to ${item}`);
  }
  const enclosing: Element[] = [];
  for (let at = reference.parentElement; at !== null; at = at.parentElement) {
    enclosing.unshift(at);
  }
  const serializer = new XMLSerializer();
  return enclosing
    .flatMap((element) => childrenNamed(element, "qti-rubric-block"))
    .filter((block) =>
      (block.getAttribute("view") ?? "").split(/\s+/).includes("candidate"),
    )
    .map((block) => serializer.serializeToString(block));
}

/**
 * The test feedback of the test at `test` with the attributes of each of
 * `selected`, each as XML.
 */
function testFeedbackOf(
  id: string,
  test: string,
  selected: readonly TestFeedbackAttributes[],
): string[] {
  const feedback = [
    ...parsed(documentText(id, test)).getElementsByTagName("qti-test-feedback"),
  ];
  const serializer = new XMLSerializer();
  return selected.map(({ access, outcome, identifier }) => {
    const found = feedback.find(
      (element) =>
        element.getAttribute("access") === access &&
        element.getAttribute("outcome-identifier") === outcome &&
        element.getAttribute("identifier") === identifier,
    );
    if (found === undefined) {
      throw new Error(`${id}: ${test} holds no such test feedback`);
    }
    return serializer.serializeToString(found);
  });
}

/**
 * The file of the fixture `id` that the module resolution file `file` of
 * its directory names for `module`, if it names one the fixture holds, as
 * interpretation INT-026 of the conformance suite reads a module location,
 * the fixture's directory standing for the package's root; with the
 * seconds to wait for it, the file's `waitSeconds` or 7, as INT-073 reads
 * the wait.
 */
function moduleLocation(
  id: string,
  file: string,
  module: string,
): { readonly path: string; readonly waitSeconds: number } | undefined {
  const resolution = RESOLUTION_FILES[fixturePath(id, file)];
  if (resolution === undefined) {
    return undefined;
  }
  const { paths, waitSeconds = 7 } = JSON.parse(resolution) as {
    readonly paths: Readonly<Record<string, string>>;
    readonly waitSeconds?: number;
  };
  const location = paths[module];
  if (location === undefined || /^[a-z][a-z0-9+.-]*:/i.test(location)) {
    return undefined;
  }
  const path = location.endsWith(".js") ? location : `${location}.js`;
  return fixturePath(id, path) in URLS ? { path, waitSeconds } : undefined;
}

/**
 * The value, in the JSON binding of QTI values, that the declaration of
 * the variable `identifier` among `declarations` gives it before any
 * processing: its default value, of single cardinality, or NULL where it
 * declares none. Throws for a value of another cardinality or of a base
 * type other than `boolean`, `float`, `identifier`, `integer`, and
 * `string`, which no fixture binds.
 */
function defaultValue(
  declarations: readonly Element[],
  identifier: string,
): QtiValue {
  const declaration = declarations.find(
    (element) => element.getAttribute("identifier") === identifier,
  );
  if (declaration === undefined) {
    throw new Error(`no variable ${identifier} is declared`);
  }
  if (declaration.getAttribute("cardinality") !== "single") {
    throw new Error(`${identifier} is not of single cardinality`);
  }
  const baseType = declaration.getAttribute("base-type") ?? "";
  const [value] = declaration.getElementsByTagName("qti-value");
  if (value === undefined) {
    return { base: null };
  }
  const text = value.textContent.trim();
  switch (baseType) {
    case "boolean":
      return { base: { boolean: text === "true" || text === "1" } };
    case "float":
    case "integer":
      return { base: { [baseType]: Number(text) } };
    case "identifier":
    case "string":
      return { base: { [baseType]: text } };
    default:
      throw new Error(`${identifier} is of the base type ${baseType}`);
  }
}

/**
 * The variables of `item` that the children `name` of `interaction` bind,
 * each by the identifier its attribute `attribute` names, with the value
 * {@link defaultValue} gives it from the declarations `declaration` of the
 * item.
 */
function boundVariables(
  item: Element,
  interaction: Element,
  name: "qti-template-variable" | "qti-context-variable",
  attribute: "template-identifier" | "identifier",
  declaration: "qti-template-declaration" | "qti-context-declaration",
): Record<string, QtiValue> {
  const declarations = [...item.getElementsByTagName(declaration)];
  return Object.fromEntries(
    [...interaction.children]
      .filter((child) => child.localName === name)
      .map((child) => {
        const identifier = child.getAttribute(attribute) ?? "";
        return [identifier, defaultValue(declarations, identifier)];
      }),
  );
}

/**
 * What the delivery system gives each portable custom interaction of the
 * item at `path` of the fixture `id`: its `data-` attributes, named as
 * `dataset` names them; the template and context variables it binds, with
 * the values their declarations give them before any processing, since a
 * fixture's item is presented as it is written; and the asset URLs, at the
 * kernel's stand-in, of the files the module resolution files of the
 * fixture's directory, at their default paths, name for the module its
 * `module` names, with their waits.
 */
function portableOf(
  id: string,
  path: string,
): ItemView["portable_custom_interactions"] {
  const url = (location: ReturnType<typeof moduleLocation>) =>
    location === undefined
      ? undefined
      : {
          url: `${KERNEL_ORIGIN}${FIXTURES_PATH}${id}/${location.path}`,
          wait_seconds: location.waitSeconds,
        };
  const item = parsed(documentText(id, path));
  return [...item.getElementsByTagName("qti-portable-custom-interaction")].map(
    (interaction) => {
      const module = interaction.getAttribute("module") ?? "";
      const primary = url(
        moduleLocation(id, "modules/module_resolution.js", module),
      );
      const fallback = url(
        moduleLocation(id, "modules/fallback_module_resolution.js", module),
      );
      return {
        response_identifier:
          interaction.getAttribute("response-identifier") ?? "",
        properties: Object.fromEntries(
          [...interaction.attributes]
            .filter(({ name }) => /^data-[a-z-]*$/.test(name))
            .map(({ name, value }) => [
              name
                .slice("data-".length)
                .replace(/-([a-z])/g, (_, letter: string) =>
                  letter.toUpperCase(),
                ),
              value,
            ]),
        ),
        template_variables: boundVariables(
          item,
          interaction,
          "qti-template-variable",
          "template-identifier",
          "qti-template-declaration",
        ),
        context_variables: boundVariables(
          item,
          interaction,
          "qti-context-variable",
          "identifier",
          "qti-context-declaration",
        ),
        modules:
          primary === undefined && fallback === undefined
            ? {}
            : {
                [module]: {
                  ...(primary === undefined ? {} : { primary }),
                  ...(fallback === undefined ? {} : { fallback }),
                },
              },
      };
    },
  );
}

/** The responses the session of the item of a fixture holds at first. */
export function responsesOf({
  subject,
}: RenderingFixture): Map<string, QtiValue> {
  return new Map(Object.entries(subject.responses ?? {}));
}

/** What the fixture `id` gives the player to show. */
export function presentation(
  id: string,
  { subject }: RenderingFixture,
): Presentation {
  const served = URLS[fixturePath(id, "fixture.json")];
  if (served === undefined) {
    throw new Error(`${id} is not served`);
  }
  const { item, test, pnp, refusal, testFeedback } = subject;
  const pnpDocument = pnp === undefined ? undefined : documentText(id, pnp);
  const supports =
    pnpDocument === undefined ? undefined : supportsOf(parsed(pnpDocument));
  const catalogCards =
    item === undefined || supports === undefined
      ? []
      : [
          ...cardsOf(documentText(id, item), supports, { kind: "item" }),
          ...childrenNamed(
            parsed(documentText(id, item)),
            "qti-assessment-stimulus-ref",
          ).flatMap((reference, index) =>
            cardsOf(
              documentText(
                id,
                new URL(
                  reference.getAttribute("href") ?? "",
                  `https://fixtures/${item}`,
                ).pathname.slice(1),
              ),
              supports,
              { kind: "stimulus", index },
            ),
          ),
        ];
  return {
    markup:
      item === undefined ? undefined : withoutCatalogs(documentText(id, item)),
    stimuli: item === undefined ? [] : stimuliOf(id, item),
    rubricBlocks:
      item === undefined || test === undefined
        ? []
        : rubricBlocksOf(id, test, item),
    testFeedback:
      test === undefined || testFeedback === undefined
        ? []
        : testFeedbackOf(id, test, testFeedback),
    portableCustomInteractions: item === undefined ? [] : portableOf(id, item),
    brokenConstraints: Object.fromEntries(
      Object.entries(refusal ?? {}).map(([response, attributes]) => [
        response as ResponseId,
        attributes.map((attribute) => {
          const constraint = CONSTRAINTS[attribute];
          if (constraint === undefined) {
            throw new Error(`${id} names no constraint ${attribute}`);
          }
          return constraint;
        }),
      ]),
    ),
    pnp:
      pnpDocument === undefined || supports === undefined
        ? undefined
        : {
            document: pnpDocument,
            supports,
            grantsBreaks: grantsBreaks(parsed(pnpDocument)),
          },
    catalogCards,
    base: new URL(".", new URL(served, location.origin)).href,
  };
}
