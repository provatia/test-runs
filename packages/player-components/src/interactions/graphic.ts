import {
  css,
  html,
  svg,
  type SVGTemplateResult,
  type TemplateResult,
} from "lit";

import { isShortcut } from "./activation.js";

/**
 * What the graphic interactions share: the image they are drawn over, the
 * coordinate space of that image, the shapes of their hotspots, and the
 * conversion of a point the candidate marks into that space (INT-061).
 */

/** The width and height of an image's coordinate space. */
export interface ImageSize {
  readonly width: number;
  readonly height: number;
}

/** A point of an image's coordinate space. */
export interface Point {
  readonly x: number;
  readonly y: number;
}

/** A hotspot's shape, in the coordinates of its image. */
export type Shape =
  | {
      readonly kind: "rect";
      readonly x: number;
      readonly y: number;
      readonly width: number;
      readonly height: number;
    }
  | {
      readonly kind: "circle";
      readonly x: number;
      readonly y: number;
      readonly radius: number;
    }
  | {
      readonly kind: "ellipse";
      readonly x: number;
      readonly y: number;
      readonly radiusX: number;
      readonly radiusY: number;
    }
  | { readonly kind: "poly"; readonly points: readonly Point[] };

/**
 * The styles of an interaction drawn over an image: the stage, which takes
 * the image's size as shown, and the overlay above it, drawn in the image's
 * coordinates, which scale with the image, with lines of a width in CSS
 * pixels whatever the scale.
 */
export const GRAPHIC_STYLES = css`
  .stage {
    position: relative;
    display: inline-block;
    max-width: 100%;
    line-height: 0;
  }
  .overlay {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    overflow: visible;
  }
  .overlay * {
    vector-effect: non-scaling-stroke;
  }
  #keys {
    max-inline-size: var(--provatia-semantic-size-column);
    margin-block: var(--provatia-semantic-space-gap-small) 0;
  }
  .halo {
    fill: transparent;
    stroke: var(--provatia-semantic-color-surface-default);
    stroke-width: var(--provatia-semantic-size-halo-default);
  }
  .line {
    fill: none;
    stroke: var(--provatia-semantic-color-border-default);
    stroke-width: var(--provatia-semantic-size-border-selected);
  }
  .focus-halo,
  .focus-line {
    display: none;
    fill: none;
  }
  /* A focused hotspot is ringed in the shape's own geometry, outside its
     halo, by a line of the focus colour between two bands of the surface's
     colour, which keep the ring at the contrast of the focus colour on the
     surface whatever the colours of the image; the browser's outline, drawn
     straight on the image, does not. */
  .hotspot:focus-visible {
    outline: none;
  }
  .hotspot:focus-visible :is(.focus-halo, .focus-line) {
    display: inline;
  }
  .focus-halo {
    stroke: var(--provatia-semantic-color-surface-default);
    stroke-width: calc(
      var(--provatia-semantic-size-halo-default) + 4 *
        var(--provatia-semantic-size-focus-width)
    );
  }
  .focus-line {
    stroke: var(--provatia-semantic-color-focus);
    stroke-width: calc(
      var(--provatia-semantic-size-halo-default) + 2 *
        var(--provatia-semantic-size-focus-width)
    );
  }
`;

/** The images of QTI's graphic interactions, by element name. */
const IMAGES = new Set(["img", "object", "picture"]);

/** The image child of `interaction`: an `img`, an `object`, or a `picture`. */
export function imageOf(interaction: Element): Element | undefined {
  return [...interaction.children].find((child) => IMAGES.has(child.localName));
}

/**
 * The width and the height `image` declares, its own or, for a `picture`,
 * those of its `img`, each `undefined` where it declares none.
 */
function declaredLengths(image: Element): {
  readonly width: number | undefined;
  readonly height: number | undefined;
} {
  const sized =
    image.localName === "picture"
      ? ([...image.children].find((child) => child.localName === "img") ??
        image)
      : image;
  const lengthOf = (name: string) => {
    const length = Number(sized.getAttribute(name));
    return length > 0 ? length : undefined;
  };
  return { width: lengthOf("width"), height: lengthOf("height") };
}

/**
 * The coordinate space of `image`, whose file, once loaded, has the size
 * `natural` (INT-061): the size it declares; with one length declared, the
 * other in the proportions of the file, as HTML lays an image out; and
 * with none, the file's size. `undefined` until the file's size is known,
 * where the image does not declare both lengths.
 */
export function imageSize(
  image: Element,
  natural: ImageSize | undefined,
): ImageSize | undefined {
  const { width, height } = declaredLengths(image);
  if (width !== undefined && height !== undefined) {
    return { width, height };
  }
  if (natural === undefined || natural.width === 0 || natural.height === 0) {
    return undefined;
  }
  if (width !== undefined) {
    return { width, height: (width * natural.height) / natural.width };
  }
  if (height !== undefined) {
    return { width: (height * natural.width) / natural.height, height };
  }
  return natural;
}

/**
 * What the keys of an image do, `words` in `language`, which describes the
 * image: shown below it where `isShown`, so that it moves nothing the
 * candidate presses.
 */
export function keysTemplate(
  words: string,
  language: string,
  isShown: boolean,
): TemplateResult {
  return html`<p id="keys" lang=${language} ?hidden=${!isShown}>${words}</p>`;
}

/** The units of an image a press of an arrow key moves a cursor by. */
const CURSOR_STEP = 1;

/**
 * The units of an image a press of an arrow key with Shift moves a cursor
 * by, which is also the radius of the circle that draws the cursor.
 */
export const CURSOR_LONG_STEP = 10;

/**
 * Where the arrow key `event` moves a cursor at `point` over an image of
 * `size`: by {@link CURSOR_STEP} units, or {@link CURSOR_LONG_STEP} with
 * Shift, staying on the whole units within the image, the type of a QTI
 * point's coordinates; `undefined` for any other key, and for a shortcut.
 */
export function movedCursor(
  point: Point,
  event: KeyboardEvent,
  size: ImageSize,
): Point | undefined {
  const step = event.shiftKey ? CURSOR_LONG_STEP : CURSOR_STEP;
  const move = {
    ArrowLeft: [-step, 0],
    ArrowRight: [step, 0],
    ArrowUp: [0, -step],
    ArrowDown: [0, step],
  }[event.key];
  if (move === undefined || isShortcut(event)) {
    return undefined;
  }
  const [x = 0, y = 0] = move;
  return {
    x: Math.min(Math.max(point.x + x, 0), Math.floor(size.width)),
    y: Math.min(Math.max(point.y + y, 0), Math.floor(size.height)),
  };
}

/** A length of `coords`, a number or a percentage of `whole`. */
function lengthOf(text: string, whole: number): number {
  const value = Number.parseFloat(text);
  return text.trim().endsWith("%") ? (value * whole) / 100 : value;
}

/**
 * The shape the `shape` and `coords` of `hotspot` give in an image of
 * `size`, as the QTI 3.0.1 information model, section 7.9, reads them: a
 * percentage of a horizontal length is of the width, of a vertical one of
 * the height, and of a radius of the smaller of the two; `default` is the
 * whole image.
 */
function shapeOf(hotspot: Element, size: ImageSize): Shape {
  const coords = (hotspot.getAttribute("coords") ?? "").split(",");
  const along = (index: number) =>
    lengthOf(coords[index] ?? "0", index % 2 === 0 ? size.width : size.height);
  switch (hotspot.getAttribute("shape")) {
    case "rect":
      return {
        kind: "rect",
        x: along(0),
        y: along(1),
        width: along(2) - along(0),
        height: along(3) - along(1),
      };
    case "circle":
      return {
        kind: "circle",
        x: along(0),
        y: along(1),
        radius: lengthOf(coords[2] ?? "0", Math.min(size.width, size.height)),
      };
    case "ellipse":
      return {
        kind: "ellipse",
        x: along(0),
        y: along(1),
        radiusX: along(2),
        radiusY: along(3),
      };
    case "poly":
      return {
        kind: "poly",
        points: Array.from(
          { length: Math.floor(coords.length / 2) },
          (_, index) => ({
            x: along(index * 2),
            y: along(index * 2 + 1),
          }),
        ),
      };
    default:
      return {
        kind: "rect",
        x: 0,
        y: 0,
        width: size.width,
        height: size.height,
      };
  }
}

/** The box that bounds `shape`, in the coordinates of its image. */
export function boxOf(shape: Shape): {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
} {
  switch (shape.kind) {
    case "rect":
      return shape;
    case "circle":
      return {
        x: shape.x - shape.radius,
        y: shape.y - shape.radius,
        width: shape.radius * 2,
        height: shape.radius * 2,
      };
    case "ellipse":
      return {
        x: shape.x - shape.radiusX,
        y: shape.y - shape.radiusY,
        width: shape.radiusX * 2,
        height: shape.radiusY * 2,
      };
    case "poly": {
      const xs = shape.points.map((point) => point.x);
      const ys = shape.points.map((point) => point.y);
      return {
        x: Math.min(...xs),
        y: Math.min(...ys),
        width: Math.max(...xs) - Math.min(...xs),
        height: Math.max(...ys) - Math.min(...ys),
      };
    }
  }
}

/** The centre of `shape`: of its box, or the mean of a polygon's points. */
export function centerOf(shape: Shape): Point {
  switch (shape.kind) {
    case "rect":
      return { x: shape.x + shape.width / 2, y: shape.y + shape.height / 2 };
    case "poly":
      return {
        x:
          shape.points.reduce((sum, point) => sum + point.x, 0) /
          shape.points.length,
        y:
          shape.points.reduce((sum, point) => sum + point.y, 0) /
          shape.points.length,
      };
    default:
      return { x: shape.x, y: shape.y };
  }
}

/** The geometry of `shape` in SVG. */
function shapeGeometry(shape: Shape): SVGTemplateResult {
  switch (shape.kind) {
    case "rect":
      return svg`<rect x=${shape.x} y=${shape.y} width=${shape.width} height=${shape.height}></rect>`;
    case "circle":
      return svg`<circle cx=${shape.x} cy=${shape.y} r=${shape.radius}></circle>`;
    case "ellipse":
      return svg`<ellipse cx=${shape.x} cy=${shape.y} rx=${shape.radiusX} ry=${shape.radiusY}></ellipse>`;
    case "poly":
      return svg`<polygon points=${shape.points.map((point) => `${String(point.x)},${String(point.y)}`).join(" ")}></polygon>`;
  }
}

/**
 * The outline of `shape` drawn over an image: its line, `.line`, above a
 * wider band, `.halo`, of the surface's colour, which keeps the line
 * visible whatever the colours of the image, and beneath both the focus
 * ring, `.focus-line` over `.focus-halo`, which shows while a group of the
 * class `hotspot` around it has the focus. An interaction wraps it in a
 * group that carries the hotspot's role, state, and listeners.
 */
export function outline(shape: Shape): SVGTemplateResult {
  const geometry = shapeGeometry(shape);
  return svg`<g class="focus-halo">${geometry}</g><g class="focus-line">${geometry}</g><g class="halo">${geometry}</g><g class="line">${geometry}</g>`;
}

/** The path of `shape` in SVG, closed. */
function pathOf(shape: Shape): string {
  switch (shape.kind) {
    case "rect":
      return `M${String(shape.x)},${String(shape.y)}h${String(shape.width)}v${String(shape.height)}h${String(-shape.width)}z`;
    case "poly":
      return `M${shape.points.map((point) => `${String(point.x)},${String(point.y)}`).join("L")}z`;
    default: {
      const [radiusX, radiusY] =
        shape.kind === "circle"
          ? [shape.radius, shape.radius]
          : [shape.radiusX, shape.radiusY];
      const half = (width: number) =>
        `a${String(radiusX)},${String(radiusY)} 0 1 0 ${String(width)},0`;
      return `M${String(shape.x - radiusX)},${String(shape.y)}${half(2 * radiusX)}${half(-2 * radiusX)}z`;
    }
  }
}

/** Whether the boxes of `one` and `other` overlap. */
function mayOverlap(one: Shape, other: Shape): boolean {
  const [a, b] = [boxOf(one), boxOf(other)];
  return (
    a.x < b.x + b.width &&
    b.x < a.x + a.width &&
    a.y < b.y + b.height &&
    b.y < a.y + a.height
  );
}

/** A hotspot as an interaction draws it. */
export interface DrawnHotspot {
  /** The hotspot's QTI element. */
  readonly element: Element;
  readonly shape: Shape;
  /** Its {@link outline}, without what an earlier hotspot hides. */
  readonly outline: SVGTemplateResult;
}

/**
 * The hotspots `elements`, in the order of the content, as drawn over an
 * image of `size`; none until the size is known. What lies inside a hotspot
 * before it is neither drawn of a hotspot nor met by a pointer: "If
 * hotspots overlap then those listed first hide overlapping hotspots that
 * appear later" (QTI 3.0.1 information model, section 5.67).
 */
export function drawnHotspots(
  elements: readonly Element[],
  size: ImageSize | undefined,
): DrawnHotspot[] {
  if (size === undefined) {
    return [];
  }
  const { width, height } = size;
  // A rectangle around the image and the outlines that leave it.
  const around = pathOf({
    kind: "rect",
    x: -width,
    y: -height,
    width: 3 * width,
    height: 3 * height,
  });
  const hotspots = elements.map((element) => ({
    element,
    shape: shapeOf(element, size),
  }));
  return hotspots.map(({ element, shape }, place) => {
    const earlier = hotspots.slice(0, place);
    const visible = earlier.reduce((drawn, { shape: hiding }, index) => {
      if (!mayOverlap(hiding, shape)) {
        return drawn;
      }
      const id = `hotspot-${String(place)}-outside-${String(index)}`;
      return svg`<clipPath id=${id}><path clip-rule="evenodd" d=${around + pathOf(hiding)}></path></clipPath><g clip-path=${`url(#${id})`}>${drawn}</g>`;
    }, outline(shape));
    return { element, shape, outline: visible };
  });
}

/**
 * The point of an image of `size`, shown in `box`, that the pointer at
 * `clientX` and `clientY` of the viewport marks, rounded to whole units, the
 * type of a QTI point's coordinates.
 */
export function pointAt(
  clientX: number,
  clientY: number,
  box: DOMRect,
  size: ImageSize,
): Point {
  return {
    x: Math.round(((clientX - box.left) * size.width) / box.width),
    y: Math.round(((clientY - box.top) * size.height) / box.height),
  };
}
