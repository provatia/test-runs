/**
 * The shapes of the places of a picture, in its pixels, as the API has them.
 * Whatever is asked of a shape, what comes of it lies within the picture.
 */
import type { Question } from "@provatia/platform-client";

/** A shape, as the API states it. */
export type Shape = Extract<
  Question,
  { kind: "places" }
>["places"][number] extends infer Place
  ? Place extends { readonly shape: string }
    ? Omit<Place, "id" | "name">
    : never
  : never;

/** How wide and how high something is. */
export interface Size {
  readonly width: number;
  readonly height: number;
}

/** The rectangle that something fills. */
export interface Box extends Size {
  readonly left: number;
  readonly top: number;
}

/** The kinds of shape that are made here. */
export type DrawnKind = "rectangle" | "circle";

/** The part of the picture that a new place is wide, and an arrow moves one. */
const NEW_PART = 0.2;
const STEP_PART = 0.01;

/** `value`, or the nearest from `least` to `greatest`. */
function clamp(value: number, least: number, greatest: number): number {
  return Math.min(Math.max(value, least), greatest);
}

/** The rectangle that `shape` fills. */
export function boxOf(shape: Shape): Box {
  switch (shape.shape) {
    case "rectangle": {
      const { left, top, width, height } = shape;
      return { left, top, width, height };
    }
    case "circle": {
      const { x, y, radius } = shape;
      return {
        left: x - radius,
        top: y - radius,
        width: 2 * radius,
        height: 2 * radius,
      };
    }
    case "outline": {
      const across = shape.corners.map(([x = 0]) => x);
      const down = shape.corners.map(([, y = 0]) => y);
      const left = Math.min(...across);
      const top = Math.min(...down);
      return {
        left,
        top,
        width: Math.max(...across) - left,
        height: Math.max(...down) - top,
      };
    }
  }
}

/** `shape` with its left and its upper edge at `left` and `top`. */
export function movedTo(
  shape: Shape,
  { left, top }: Pick<Box, "left" | "top">,
  picture: Size,
): Shape {
  const box = boxOf(shape);
  const across =
    clamp(Math.round(left), 0, picture.width - box.width) - box.left;
  const down = clamp(Math.round(top), 0, picture.height - box.height) - box.top;
  switch (shape.shape) {
    case "rectangle":
      return { ...shape, left: shape.left + across, top: shape.top + down };
    case "circle":
      return { ...shape, x: shape.x + across, y: shape.y + down };
    case "outline":
      return {
        ...shape,
        corners: shape.corners.map(([x = 0, y = 0]) => [x + across, y + down]),
      };
  }
}

/**
 * `shape` as wide and as high as `size` says, its left and its upper edge
 * where they were. A circle follows the one that changes, and an outline
 * keeps its size.
 */
export function sizedTo(
  shape: Shape,
  size: Partial<Size>,
  picture: Size,
): Shape {
  const { left, top, ...before } = boxOf(shape);
  const { width, height } = { ...before, ...size };
  const across = picture.width - left;
  const down = picture.height - top;
  switch (shape.shape) {
    case "rectangle":
      return {
        ...shape,
        width: clamp(Math.round(width), 1, across),
        height: clamp(Math.round(height), 1, down),
      };
    case "circle": {
      const wanted = width === before.width ? height : width;
      // Half a pixel goes the way the size goes, so that a step of one tells.
      const half = wanted / 2;
      const radius = clamp(
        wanted < before.width ? Math.ceil(half - 0.5) : Math.round(half),
        1,
        Math.floor(Math.min(across, down) / 2),
      );
      return { ...shape, radius, x: left + radius, y: top + radius };
    }
    case "outline":
      return shape;
  }
}

/** The shape `kind` that fills `box`, as far as it can. */
export function shapeIn(kind: DrawnKind, box: Box, picture: Size): Shape {
  const least: Shape =
    kind === "circle"
      ? { shape: kind, x: 1, y: 1, radius: 1 }
      : { shape: kind, left: 0, top: 0, width: 1, height: 1 };
  return sizedTo(movedTo(least, box, picture), box, picture);
}

/** A new shape `kind` in the middle of `picture`. */
export function newShape(kind: DrawnKind, picture: Size): Shape {
  const side = Math.min(picture.width, picture.height) * NEW_PART;
  const { width, height } =
    kind === "circle"
      ? { width: side, height: side }
      : { width: picture.width * NEW_PART, height: picture.height * NEW_PART };
  return shapeIn(
    kind,
    {
      left: (picture.width - width) / 2,
      top: (picture.height - height) / 2,
      width,
      height,
    },
    picture,
  );
}

/** The pixels that an arrow key moves a place along a side of `pixels`. */
export function stepOf(pixels: number): number {
  return Math.max(1, Math.round(pixels * STEP_PART));
}

/** Whether `corners` do not all lie in one line, which the API refuses. */
function encloses(corners: readonly (readonly number[])[]): boolean {
  const [[left = 0, top = 0] = []] = corners;
  const ways = corners.map(([x = 0, y = 0]) => [x - left, y - top] as const);
  return ways.some(([x, y]) =>
    ways.some(([along, down]) => x * down !== y * along),
  );
}

/**
 * `shape` on a picture of `to`, where it was on one of `from`. An outline that
 * would be a line there is the rectangle it filled.
 */
export function rescaled(shape: Shape, from: Size, to: Size): Shape {
  const across = to.width / from.width;
  const down = to.height / from.height;
  if (shape.shape === "outline") {
    const corners = shape.corners.map(([x = 0, y = 0]) => [
      Math.round(x * across),
      Math.round(y * down),
    ]);
    if (encloses(corners)) {
      return { ...shape, corners };
    }
  }
  const { left, top, width, height } = boxOf(shape);
  return shapeIn(
    shape.shape === "circle" ? "circle" : "rectangle",
    {
      left: left * across,
      top: top * down,
      width: width * across,
      height: height * down,
    },
    to,
  );
}

/**
 * `pixels` in percent of a side of `side`, with no more decimals than name
 * the same pixel again.
 */
export function percentOf(pixels: number, side: number): number {
  const percent = (100 * pixels) / side;
  const short = [0, 1, 2, 3].map((digits) => Number(percent.toFixed(digits)));
  return (
    short.find((each) => Math.round((each * side) / 100) === pixels) ?? percent
  );
}
