import { QTI_NAMESPACE } from "./content-document.js";
import { directionOf } from "./direction.js";

/** The names `text` holds, separated by white space. */
function names(text: string): string[] {
  return text.trim().split(/\s+/);
}

/**
 * The phrasing elements of the subset, those of HTML5 and `acronym`, `big`,
 * and `tt` of HTML 4, apart from `img`, `object`, and `picture`, which name
 * a file or hold an element that does.
 */
const INLINE_ELEMENTS = new Set(
  names(`
  a abbr acronym b bdi bdo big br cite code dfn em i kbd label q ruby samp
  small span strong sub sup tt var
  `),
);

/**
 * The elements of the subset that take no attribute but the global ones, with
 * the inline ones: `a` too, whose `href` and `type` a link shown as its text
 * does not carry.
 */
const PLAIN_ELEMENTS: ReadonlySet<string> = new Set([
  ...INLINE_ELEMENTS,
  ...names(`
  address article aside caption dd div dl dt figcaption figure footer h1 h2 h3
  h4 h5 h6 header hr li nav ol p picture pre rb rp rt rtc section summary tbody
  template tfoot thead tr ul
  `),
]);

/** The attributes of `td` and `th`. */
const CELL_ATTRIBUTES = names(
  "abbr align axis colspan headers rowspan scope valign",
);

/** The attributes of `audio`, which `video` has too. */
const MEDIA_ATTRIBUTES = names(
  "autoplay controls crossorigin loop muted preload src",
);

/**
 * The other elements of the HTML subset QTI 3 allows in content, as the QTI
 * 3.0.1 XSD (imsqti_asiv3p0p1_v1p0.xsd) declares it, each with the
 * attributes its type allows beyond the global ones. The XSD also allows
 * `mediagroup` on `audio` and `video`, which is not copied: the HTML Living
 * Standard does not define it, so no browser acts on it.
 */
const ALLOWED_ATTRIBUTES: Readonly<Record<string, readonly string[]>> = {
  audio: MEDIA_ATTRIBUTES,
  bdo: ["title"],
  blockquote: ["cite"],
  col: ["span"],
  colgroup: ["span"],
  details: ["open"],
  img: names("alt height longdesc src width"),
  object: names("data height type width"),
  param: names("name type value valuetype"),
  q: ["cite"],
  source: names("media sizes src srcset type"),
  table: ["summary"],
  td: CELL_ATTRIBUTES,
  th: CELL_ATTRIBUTES,
  track: names("default kind label src srclang"),
  video: [...MEDIA_ATTRIBUTES, "height", "poster", "width"],
};

/**
 * The global attributes of the subset that a browser acts on, but for the
 * language and the direction, which {@link copyLanguage} copies. The XSD's
 * other global attributes are not copied here: `label`, to which HTML gives a
 * meaning on a track alone, `xml:base`, and the `data-` attributes that carry
 * speech and catalog references, of which the registry gives an element those
 * that concern the supports with {@link copySupportAttributes}.
 */
const GLOBAL_ATTRIBUTES = new Set(["class", "id", "role"]);

/**
 * The boolean attributes of the subset. The XSD gives each the values
 * `true`, `false`, and the attribute's own name, and `open` those of
 * `xs:boolean`, since an XML attribute is never written without a value;
 * HTML reads an attribute's presence as true, so one that is false is not
 * carried over and one that is true is carried over empty.
 */
const BOOLEAN_ATTRIBUTES = new Set(
  names("autoplay controls default loop muted open"),
);

/** The attributes whose value is a URL a browser follows only when asked. */
const LINK_ATTRIBUTES = new Set(["cite", "longdesc"]);

/** The attributes whose value is a URL a browser loads. */
const LOADED_ATTRIBUTES = new Set(["data", "poster", "src"]);

/**
 * The media types an `object` element is shown for, capturing the kind of
 * media: images, audio, and video, apart from SVG, an image that runs
 * scripts.
 */
const EMBEDDED_TYPE = /^(image|audio|video)\/[a-z0-9!#$&^_.+-]+$/;

/**
 * The QTI elements a candidate operates besides the interactions, whose
 * names end in `-interaction`: the choices, and the label an inline choice
 * interaction shows until a choice is made, which names its control.
 */
const OPERATED_ELEMENTS = new Set(
  names(`
  qti-associable-hotspot qti-gap qti-gap-img qti-gap-text qti-hotspot-choice
  qti-hottext qti-inline-choice qti-label qti-simple-associable-choice
  qti-simple-choice
  `),
);

/**
 * The elements of a rendering a candidate operates: the component of an
 * interaction, which names the response it is bound to, media with the
 * browser's controls of playback, the volume beside any media, and the
 * summary of a disclosure.
 */
const OPERATED_RENDERING =
  "[data-response-identifier], audio[controls], video[controls], provatia-volume-control, summary";

/** The elements of the subset that may name a file. */
const FILE_ELEMENTS = new Set(names("audio img object source track video"));

/** Whether `name` is an element of the HTML subset. */
export function isHtmlSubsetElement(name: string): boolean {
  return PLAIN_ELEMENTS.has(name) || Object.hasOwn(ALLOWED_ATTRIBUTES, name);
}

/**
 * Whether `element` is inline HTML that names no file, the only QTI content
 * that MathML and SSML hold (INT-079): an element of the QTI namespace that
 * is a phrasing element of the subset, and holds no element of QTI's own
 * vocabulary, named `qti-`, and no element that may name a file.
 */
export function isInlineHtmlNamingNoFile(element: Element): boolean {
  return (
    element.namespaceURI === QTI_NAMESPACE &&
    INLINE_ELEMENTS.has(element.localName) &&
    ![...element.getElementsByTagNameNS(QTI_NAMESPACE, "*")].some(
      (inner) =>
        inner.localName.startsWith("qti-") ||
        FILE_ELEMENTS.has(inner.localName),
    )
  );
}

/**
 * `url`, resolved against `base`, if it is an `http` or `https` URL: a URL
 * of another scheme, such as `javascript:`, is not carried over.
 */
function resolveUrl(url: string, base: URL): string | undefined {
  try {
    const resolved = new URL(url, base);
    return resolved.protocol === "http:" || resolved.protocol === "https:"
      ? resolved.href
      : undefined;
  } catch {
    // A value that is not a URL is dropped like one of another scheme: the
    // attribute is not carried over, and nothing else depends on it.
    return undefined;
  }
}

/**
 * `url`, by which content loads a file, resolved against `base`, the URL of
 * the kernel, if it stays on the kernel's origin: the kernel serves every
 * asset, and no other site learns who is shown the content.
 */
export function loadedUrl(url: string, base: URL): string | undefined {
  const resolved = resolveUrl(url, base);
  return resolved !== undefined && new URL(resolved).origin === base.origin
    ? resolved
    : undefined;
}

/**
 * An image candidate of a `srcset`, as the HTML Living Standard splits them
 * ("parse a srcset attribute"): its URL, which holds no white space and ends
 * before the commas that end it, and otherwise its descriptors, up to a comma
 * outside parentheses.
 */
const CANDIDATE = /([^\s,](?:\S*[^\s,])?)(?:,+|((?:[^,(]|\([^)]*\)?)*))/g;

/** The value of `srcset` with each candidate's URL as {@link loadedUrl} gives it. */
function resolveSrcset(srcset: string, base: URL): string | undefined {
  const candidates = Array.from(
    srcset.matchAll(CANDIDATE),
    ([, url = "", descriptors = ""]) => {
      const resolved = loadedUrl(url, base);
      return resolved && `${resolved} ${descriptors.trim()}`.trim();
    },
  );
  return candidates.every((candidate) => candidate !== undefined)
    ? candidates.join(", ")
    : undefined;
}

/**
 * The value an HTML boolean attribute takes for the QTI value `value`:
 * empty for true, and none for false, `false` or `0`.
 */
function booleanValue(value: string): string | undefined {
  return value === "false" || value === "0" ? undefined : "";
}

/**
 * Gives `element` the language that the QTI element `source` states, in
 * `xml:lang` or, without one, in `lang`, and its direction: the `dir` it
 * states, or else, and for `auto`, that of the language, where it is not
 * empty (INT-139).
 */
export function copyLanguage(source: Element, element: Element): void {
  const language =
    source.getAttribute("xml:lang") ?? source.getAttribute("lang");
  const stated = source.getAttribute("dir");
  const direction =
    language && (stated ?? "auto") === "auto" ? directionOf(language) : stated;
  if (language !== null) {
    element.setAttribute("lang", language);
  }
  if (direction !== null) {
    element.setAttribute("dir", direction);
  }
}

/**
 * Copies to `element` the attributes of `source` that the subset lets it
 * carry: the global ones, those named `aria-`, and `allowed`, with URLs
 * resolved against `base`.
 */
function copyAttributes(
  source: Element,
  element: Element,
  allowed: readonly string[],
  base: URL,
): void {
  for (const { name, value: stated } of source.attributes) {
    if (
      !GLOBAL_ATTRIBUTES.has(name) &&
      !name.startsWith("aria-") &&
      !allowed.includes(name)
    ) {
      continue;
    }
    const value = BOOLEAN_ATTRIBUTES.has(name)
      ? booleanValue(stated)
      : name === "srcset"
        ? resolveSrcset(stated, base)
        : LOADED_ATTRIBUTES.has(name)
          ? loadedUrl(stated, base)
          : LINK_ATTRIBUTES.has(name)
            ? resolveUrl(stated, base)
            : stated;
    if (value !== undefined) {
      element.setAttribute(name, value);
    }
  }
  copyLanguage(source, element);
}

/** Whether the QTI element `name` names is an interaction or a choice. */
function isOperatedName(name: string): boolean {
  return name.endsWith("-interaction") || OPERATED_ELEMENTS.has(name);
}

/**
 * Whether a candidate operates the QTI element `source`, which `element`
 * shows: an interaction, a choice or what a choice holds, an element that
 * holds one, an element whose rendering is or holds a control, or an
 * element that refers to a catalog or holds one that does, where the item
 * renderer may later present a card's control.
 */
function isOperated(source: Element, element: Element): boolean {
  for (let at: Element | null = source; at !== null; at = at.parentElement) {
    if (OPERATED_ELEMENTS.has(at.localName)) {
      return true;
    }
  }
  return (
    isOperatedName(source.localName) ||
    [...source.getElementsByTagName("*")].some((held) =>
      isOperatedName(held.localName),
    ) ||
    element.matches(OPERATED_RENDERING) ||
    element.querySelector(OPERATED_RENDERING) !== null ||
    source.matches("[data-catalog-idref]") ||
    source.querySelector("[data-catalog-idref]") !== null
  );
}

/**
 * Copies to `element` the attributes of the QTI element `source` that
 * concern the candidate's supports: the catalog it refers to, by
 * `data-catalog-idref`, at which the item renderer presents the catalog's
 * cards that the supports select; and `data-qti-suppress-tts`, which
 * read-aloud reads. Where it names `screen-reader` or `all`, `element` is
 * hidden from assistive technology by `aria-hidden`, as the QTI 3 shared
 * vocabulary, section 1.1.1.3, recommends, unless a candidate operates
 * it: a control hidden so would keep its place in the order of focus
 * without a name, which WCAG 2.2 success criterion 4.1.2 forbids. It is
 * called once `element` holds the rendering of what `source` holds.
 */
export function copySupportAttributes(source: Element, element: Element): void {
  const catalog = source.getAttribute("data-catalog-idref");
  if (catalog !== null) {
    element.setAttribute("data-catalog-idref", catalog);
  }
  const suppressed = source.getAttribute("data-qti-suppress-tts");
  if (suppressed !== null) {
    element.setAttribute("data-qti-suppress-tts", suppressed);
    if (
      (suppressed === "screen-reader" || suppressed === "all") &&
      !isOperated(source, element)
    ) {
      element.setAttribute("aria-hidden", "true");
    }
  }
}

/**
 * Copies to `element` the ARIA attributes of the QTI element `source`:
 * `role` and those named `aria-`.
 */
export function copyAria(source: Element, element: Element): void {
  for (const attribute of source.attributes) {
    if (attribute.name === "role" || attribute.name.startsWith("aria-")) {
      element.setAttribute(attribute.name, attribute.value);
    }
  }
}

/**
 * Copies to `element` the attributes of the QTI element `source` that
 * any element of content carries to the element showing it: its `id`,
 * the language and direction of its text, and its ARIA attributes.
 */
export function copyGlobalAttributes(source: Element, element: Element): void {
  const id = source.getAttribute("id");
  if (id !== null) {
    element.id = id;
  }
  copyLanguage(source, element);
  copyAria(source, element);
}

/**
 * Requests the media and text tracks of `media`, an `audio` or a `video`
 * element, without credentials in CORS mode. The kernel serves assets to
 * any origin, and a browser fetches a text track of another origin only in
 * CORS mode, which the media element's `crossorigin` sets (HTML Living
 * Standard, "Sourcing out-of-band text tracks"). It starts muted where
 * content gives it `muted`, the default value for muting, which an element
 * a script creates does not take from the attribute it is given later. It has
 * the browser's controls where content gives it neither `controls` nor
 * `autoplay`, as nothing would start it otherwise, and repeats, as `loop` asks,
 * only where it has them, which stop it: without them, media that starts by
 * itself plays once (INT-105).
 */
export function prepareMedia(media: HTMLMediaElement): void {
  media.setAttribute("crossorigin", "anonymous");
  media.muted = media.defaultMuted;
  media.controls ||= !media.autoplay;
  media.loop &&= media.controls;
}

/**
 * An HTML element of the subset for the QTI element `source`, carrying the
 * attributes the subset allows, with URLs resolved against `base`. An `a`
 * element is shown as a `span` of its content, without its `href` or
 * `type`: following a link would open a browsing context outside the
 * attempt, which no sandbox contains. An `audio` or a `video` element
 * offers the browser's controls of playback where it has `controls`.
 */
export function htmlElement(source: Element, base: URL): HTMLElement {
  const name = source.localName;
  const element = document.createElement(name === "a" ? "span" : name);
  copyAttributes(source, element, ALLOWED_ATTRIBUTES[name] ?? [], base);
  if (element instanceof HTMLMediaElement) {
    prepareMedia(element);
  }
  return element;
}

/**
 * `ruby`, a rendered `ruby` element, followed by the text of its
 * annotations, in brackets, as text that is not seen, both in a `span`, and
 * the annotations hidden from assistive technology. The text follows the
 * `ruby` rather than sitting in it, which would make it a base of the ruby
 * and part of the text a candidate copies. A browser exposes an annotation as the
 * description of its base, which VoiceOver does not read with the text: so
 * a candidate with a screen reader hears the reading a sighted one reads
 * over the kanji, once (`specs/player/rendering` "Reading of ruby"). A
 * ruby whose content says itself whether an annotation is hidden keeps
 * what it says.
 */
export function withSpokenAnnotations(ruby: HTMLElement): HTMLElement {
  const annotations = [...ruby.children].filter(
    (child) => child.localName === "rt" || child.localName === "rtc",
  );
  const text = annotations.map((annotation) => annotation.textContent.trim());
  if (
    text.join("") === "" ||
    annotations.some((annotation) => annotation.hasAttribute("aria-hidden"))
  ) {
    return ruby;
  }
  for (const annotation of annotations) {
    annotation.setAttribute("aria-hidden", "true");
  }
  const spoken = document.createElement("span");
  spoken.className = "qti-visually-hidden";
  spoken.textContent = `(${text.join("")})`;
  const read = document.createElement("span");
  read.append(ruby, spoken);
  return read;
}

/**
 * A copy of `content` with each annotation of a ruby in brackets, but for a
 * ruby that brings its own, as `rp`: for where text alone stands for the
 * content (`specs/player/rendering` "Reading of ruby").
 */
export function withBracketedAnnotations(content: Element): Element {
  const copy = content.cloneNode(true) as Element;
  for (const annotation of copy.querySelectorAll(
    "ruby:not(:has(rp)) > :is(rt, rtc)",
  )) {
    if (annotation.textContent.trim() !== "") {
      annotation.prepend("(");
      annotation.append(")");
    }
  }
  return copy;
}

/**
 * The element that shows `object`, a QTI `object` element, if the subset
 * shows it. It is an `img` for an image type, with the fallback text as
 * `alt`, or an `audio` or `video` element with the browser's controls,
 * which an `object` cannot ask for, labelled by that text. The object's URL is resolved against `base`.
 *
 * A browser renders an HTML `object` by the media type its server sends,
 * whatever the `type` attribute says, so none is ever rendered. An object
 * of another type, SVG, or no type, or whose URL {@link loadedUrl} refuses, is
 * shown by no element, and its fallback content takes its place.
 */
export function objectMedia(
  object: Element,
  base: URL,
): HTMLElement | undefined {
  const [essence = ""] = (object.getAttribute("type") ?? "").split(";");
  const type = essence.trim().toLowerCase();
  const kind = EMBEDDED_TYPE.exec(type)?.[1];
  const data = object.getAttribute("data");
  const source = data === null ? undefined : loadedUrl(data, base);
  if (kind === undefined || type === "image/svg+xml" || source === undefined) {
    return undefined;
  }
  const text = withBracketedAnnotations(object)
    .textContent.replaceAll(/\s+/g, " ")
    .trim();
  const media = document.createElement(kind === "image" ? "img" : kind);
  if (kind === "image") {
    media.setAttribute("alt", text);
  } else if (text !== "") {
    media.setAttribute("aria-label", text);
  }
  copyAttributes(
    object,
    media,
    kind === "audio" ? [] : ["height", "width"],
    base,
  );
  if (media instanceof HTMLMediaElement) {
    prepareMedia(media);
  }
  media.setAttribute("src", source);
  return media;
}
