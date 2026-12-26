/**
 * What MathML 3 has and MathML Core leaves out, drawn with what every browser
 * has. Left to them, one shows each `menclose` as a long division and another
 * without its lines, the numbers of a sum in columns run together into one, and
 * a vector looks like its length. The sections named here are of
 * https://www.w3.org/TR/MathML3/chapter3.html.
 */
import { MATHML_NAMESPACE } from "./content-document.js";
import { fenced } from "./fences.js";
import { heldFor } from "./response-values.js";

/** An element of MathML named `name` that holds `content`. */
function mathml(
  name: string,
  ...content: readonly (Node | string)[]
): MathMLElement {
  const element = document.createElementNS(MATHML_NAMESPACE, name);
  element.append(...content);
  return element;
}

/** An operator `text` of an expression, such as a fence. */
function operator(text: string, role: "fence" | "separator"): Element {
  const element = mathml("mo", text);
  element.setAttribute(role, "true");
  return element;
}

/** The characters that a `mathvariant` writes otherwise, section 3.2.2. */
const PLAIN =
  "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyzΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡΣΤΥΦΧΨΩαβγδεζηθικλμνξοπρςστυφχψω0123456789";

/** What each writes in their place, as far as Unicode has it. */
const VARIANTS: Readonly<Record<string, string>> = {
  bold: "𝐀𝐁𝐂𝐃𝐄𝐅𝐆𝐇𝐈𝐉𝐊𝐋𝐌𝐍𝐎𝐏𝐐𝐑𝐒𝐓𝐔𝐕𝐖𝐗𝐘𝐙𝐚𝐛𝐜𝐝𝐞𝐟𝐠𝐡𝐢𝐣𝐤𝐥𝐦𝐧𝐨𝐩𝐪𝐫𝐬𝐭𝐮𝐯𝐰𝐱𝐲𝐳𝚨𝚩𝚪𝚫𝚬𝚭𝚮𝚯𝚰𝚱𝚲𝚳𝚴𝚵𝚶𝚷𝚸𝚺𝚻𝚼𝚽𝚾𝚿𝛀𝛂𝛃𝛄𝛅𝛆𝛇𝛈𝛉𝛊𝛋𝛌𝛍𝛎𝛏𝛐𝛑𝛒𝛓𝛔𝛕𝛖𝛗𝛘𝛙𝛚𝟎𝟏𝟐𝟑𝟒𝟓𝟔𝟕𝟖𝟗",
  "bold-italic":
    "𝑨𝑩𝑪𝑫𝑬𝑭𝑮𝑯𝑰𝑱𝑲𝑳𝑴𝑵𝑶𝑷𝑸𝑹𝑺𝑻𝑼𝑽𝑾𝑿𝒀𝒁𝒂𝒃𝒄𝒅𝒆𝒇𝒈𝒉𝒊𝒋𝒌𝒍𝒎𝒏𝒐𝒑𝒒𝒓𝒔𝒕𝒖𝒗𝒘𝒙𝒚𝒛𝜜𝜝𝜞𝜟𝜠𝜡𝜢𝜣𝜤𝜥𝜦𝜧𝜨𝜩𝜪𝜫𝜬𝜮𝜯𝜰𝜱𝜲𝜳𝜴𝜶𝜷𝜸𝜹𝜺𝜻𝜼𝜽𝜾𝜿𝝀𝝁𝝂𝝃𝝄𝝅𝝆𝝇𝝈𝝉𝝊𝝋𝝌𝝍𝝎",
  "double-struck": "𝔸𝔹ℂ𝔻𝔼𝔽𝔾ℍ𝕀𝕁𝕂𝕃𝕄ℕ𝕆ℙℚℝ𝕊𝕋𝕌𝕍𝕎𝕏𝕐ℤ𝕒𝕓𝕔𝕕𝕖𝕗𝕘𝕙𝕚𝕛𝕜𝕝𝕞𝕟𝕠𝕡𝕢𝕣𝕤𝕥𝕦𝕧𝕨𝕩𝕪𝕫",
  fraktur: "𝔄𝔅ℭ𝔇𝔈𝔉𝔊ℌℑ𝔍𝔎𝔏𝔐𝔑𝔒𝔓𝔔ℜ𝔖𝔗𝔘𝔙𝔚𝔛𝔜ℨ𝔞𝔟𝔠𝔡𝔢𝔣𝔤𝔥𝔦𝔧𝔨𝔩𝔪𝔫𝔬𝔭𝔮𝔯𝔰𝔱𝔲𝔳𝔴𝔵𝔶𝔷",
  script: "𝒜ℬ𝒞𝒟ℰℱ𝒢ℋℐ𝒥𝒦ℒℳ𝒩𝒪𝒫𝒬ℛ𝒮𝒯𝒰𝒱𝒲𝒳𝒴𝒵𝒶𝒷𝒸𝒹ℯ𝒻ℊ𝒽𝒾𝒿𝓀𝓁𝓂𝓃ℴ𝓅𝓆𝓇𝓈𝓉𝓊𝓋𝓌𝓍𝓎𝓏",
};

/** `text` in the characters of `variant`. */
function inVariant(text: string, variant: string): string {
  const written = Array.from(heldFor(VARIANTS, variant) ?? "");
  return Array.from(
    text,
    (character) => written[PLAIN.indexOf(character)] ?? character,
  ).join("");
}

/** A line, in the colour of the formula. */
const LINE = "0.06em solid";

/** The notations of a `menclose` with a line along every side, section 3.3.9. */
const FRAMES = ["box", "roundedbox", "circle"];

/** Those with a line along each side. */
const SIDES: Readonly<Record<string, readonly string[]>> = {
  top: [...FRAMES, "top", "longdiv", "actuarial"],
  right: [...FRAMES, "right", "actuarial", "madruwb"],
  bottom: [...FRAMES, "bottom", "madruwb"],
  left: [...FRAMES, "left"],
};

/**
 * Those with a strike, by where a gradient runs whose middle is the strike: one
 * towards a corner has it between the two others.
 */
const STRIKES: Readonly<Record<string, string>> = {
  "bottom right": "updiagonalstrike",
  "bottom left": "downdiagonalstrike",
  bottom: "horizontalstrike",
  right: "verticalstrike",
};

/** `content` with the lines of `notations` around and through it. */
function enclosed(content: Node, notations: readonly string[]): MathMLElement {
  const element = mathml(
    notations.includes("radical") ? "msqrt" : "mrow",
    ...(notations.includes("longdiv") ? [operator(")", "fence")] : []),
    content,
  );
  const { style } = element;
  for (const [side, drawing] of Object.entries(SIDES)) {
    if (drawing.some((notation) => notations.includes(notation))) {
      style.setProperty(`border-${side}`, LINE);
      style.setProperty(`padding-${side}`, "0.15em");
    }
  }
  if (notations.includes("circle")) {
    style.borderRadius = "50%";
  } else if (notations.includes("roundedbox")) {
    style.borderRadius = "0.3em";
  }
  style.backgroundImage = Object.entries(STRIKES)
    .filter(([, strike]) => notations.includes(strike))
    .map(
      ([to]) =>
        `linear-gradient(to ${to}, transparent calc(50% - 0.03em), currentcolor calc(50% - 0.03em) calc(50% + 0.03em), transparent calc(50% + 0.03em))`,
    )
    .join(", ");
  return element;
}

/** Puts what `cell` holds, as one row, at one `side` of it. */
function align(cell: MathMLElement, side: string): void {
  const row = mathml("mrow", ...cell.childNodes);
  // Chromium moves the row of a cell by none of the values without a prefix,
  // and WebKit would move the parts of the row by it too.
  cell.style.textAlign = `-webkit-${side}`;
  row.style.textAlign = "start";
  cell.append(row);
}

/**
 * `rows` under one another at one `side`, with a line where one is an `msline`.
 */
function stacked(rows: readonly Element[], side: string): MathMLElement {
  const cells: MathMLElement[] = [];
  for (const row of rows) {
    if (row.localName === "msline") {
      cells.at(-1)?.style.setProperty("border-bottom", LINE);
    } else {
      const cell = mathml("mtd", row);
      align(cell, side);
      cells.push(cell);
    }
  }
  return mathml("mtable", ...cells.map((cell) => mathml("mtr", cell)));
}

/** `rows`, with those of a group in its place. */
function ungrouped(rows: readonly Element[]): Element[] {
  return rows.flatMap((row) =>
    row.localName === "msgroup" ? [...row.children] : [row],
  );
}

/**
 * The most digits that a row is moved by. No sum has as many, and the number
 * that the content states must not take the memory of the page.
 */
const MOST_DIGITS = 40;

/** `row`, moved to the left by as much room as `digits` take. */
function movedBy(digits: string, row: Element): Element {
  return digits === "" || row.localName === "msline"
    ? row
    : mathml("mrow", row, mathml("mphantom", mathml("mn", digits)));
}

/** `rows`, each moved so that every `point` stands under the one above. */
function byPoint(rows: readonly Element[], point: string): Element[] {
  const decimalsOf = ({ textContent }: Element) =>
    textContent.slice(`${textContent}${point}`.indexOf(point));
  const longest = rows
    .map(decimalsOf)
    .reduce((one, other) => (other.length > one.length ? other : one), "");
  return rows.map((row) => movedBy(longest.slice(decimalsOf(row).length), row));
}

/** Aligns the columns of `table`, and draws its lines, as `source` has them. */
function rule(table: MathMLElement, source: Element): void {
  // The last value holds for every column or row after it, section 3.5.1.
  const given = (name: string) => {
    const values = (source.getAttribute(name) ?? "").trim().split(/\s+/);
    return (index: number) => values[index] ?? values.at(-1) ?? "";
  };
  const [side, columnLine, rowLine, frame] = [
    given("columnalign"),
    given("columnlines"),
    given("rowlines"),
    given("frame"),
  ];
  const isLine = (value: string) => value === "solid" || value === "dashed";
  [...table.children].forEach((row, index, rows) => {
    [...row.children].forEach((cell, column, cells) => {
      if (!(cell instanceof MathMLElement)) {
        return;
      }
      if (side(column) !== "" && cell.style.textAlign === "") {
        align(cell, side(column));
      }
      if (column < cells.length - 1 && isLine(columnLine(column))) {
        cell.style.borderInlineEnd = LINE;
      }
      if (index < rows.length - 1 && isLine(rowLine(index))) {
        cell.style.borderBottom = LINE;
      }
    });
  });
  if (isLine(frame(0))) {
    table.style.border = LINE;
  }
}

/** `elements` in the lines that a forced break parts, section 3.1.7.1. */
function linesOf(elements: readonly Element[]): Element[][] {
  const lines: Element[][] = [[]];
  for (const element of elements) {
    if (element.matches('mspace[linebreak="newline"]')) {
      lines.push([]);
    } else {
      lines.at(-1)?.push(element);
    }
  }
  return lines;
}

/**
 * The element of the page that draws the MathML element `source`, holding
 * `content`, its rendered content.
 */
export function drawn(
  source: Element,
  content: DocumentFragment,
): MathMLElement {
  const name = source.localName;
  const children = [...content.children];
  const stated = (attribute: string) =>
    source.closest(`[${attribute}]`)?.getAttribute(attribute);
  switch (name) {
    case "mfenced":
      return mathml("mrow", ...fenced(source, children, operator));
    case "menclose":
      return enclosed(
        content,
        (source.getAttribute("notation") ?? "longdiv").trim().split(/\s+/),
      );
    case "mi":
    case "mn":
      return mathml(
        name,
        inVariant(content.textContent, stated("mathvariant") ?? ""),
      );
    case "msrow":
      return mathml("mrow", content);
    case "msgroup": {
      const shift = Number(source.getAttribute("shift") ?? 0);
      return mathml(
        name,
        ...children.flatMap((row, index) => {
          const digits = Math.min(Math.max(0, index * shift), MOST_DIGITS);
          return ungrouped([row]).map((one) =>
            movedBy("0".repeat(digits), one),
          );
        }),
      );
    }
    case "mstack": {
      const side = stated("stackalign") ?? "decimalpoint";
      const rows = ungrouped(children);
      return side === "decimalpoint"
        ? stacked(byPoint(rows, stated("decimalpoint") ?? "."), "right")
        : stacked(rows, side);
    }
    case "mlabeledtr":
      // Its first cell is its label, which stands after its columns.
      return mathml("mtr", ...children.slice(1), ...children.slice(0, 1));
    case "mtd": {
      const cell = mathml(name, content);
      const side = source.getAttribute("columnalign");
      if (side !== null) {
        align(cell, side);
      }
      return cell;
    }
    case "mtable": {
      const table = mathml(name, content);
      rule(table, source);
      return table;
    }
  }
  const lines = linesOf(children);
  return lines.length > 1
    ? mathml(
        name,
        stacked(
          lines.map((line) => mathml("mrow", ...line)),
          "left",
        ),
      )
    : mathml(name, content);
}
