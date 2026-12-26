/**
 * A place as it is drawn over its picture. Each side stands in percent of the
 * picture, so that it is exact at every width, while the lines, the number,
 * and the handle keep their size.
 */
import type { ReactNode } from "react";

import { type Box, boxOf, type Shape, type Size } from "./shapes.ts";

/** `pixels` as an attribute in percent of a side of `side` pixels. */
function percent(pixels: number, side: number): string {
  return `${String((100 * pixels) / side)}%`;
}

/** The line around `shape`, as the class `className` draws it. */
function Line({
  shape,
  picture,
  className,
}: {
  readonly shape: Shape;
  readonly picture: Size;
  readonly className: string;
}): ReactNode {
  const { left, top, width, height } = boxOf(shape);
  const box = {
    x: percent(left, picture.width),
    y: percent(top, picture.height),
    width: percent(width, picture.width),
    height: percent(height, picture.height),
  };
  switch (shape.shape) {
    case "rectangle":
      return <rect {...box} className={className} />;
    case "circle":
      return (
        <ellipse
          cx={percent(shape.x, picture.width)}
          cy={percent(shape.y, picture.height)}
          rx={percent(shape.radius, picture.width)}
          ry={percent(shape.radius, picture.height)}
          className={className}
        />
      );
    case "outline":
      return (
        <svg
          {...box}
          viewBox={[left, top, width, height].join(" ")}
          preserveAspectRatio="none"
          overflow="visible"
        >
          <polygon
            points={shape.corners.map((corner) => corner.join(",")).join(" ")}
            className={className}
          />
        </svg>
      );
  }
}

/** `shape` over `picture`: light beside dark, which shows on any picture. */
export function DrawnShape({
  shape,
  picture,
}: {
  readonly shape: Shape;
  readonly picture: Size;
}): ReactNode {
  return (
    <>
      <Line shape={shape} picture={picture} className="staff-picture-halo" />
      <Line shape={shape} picture={picture} className="staff-picture-focus" />
      <Line shape={shape} picture={picture} className="staff-picture-dark" />
      <Line shape={shape} picture={picture} className="staff-picture-light" />
    </>
  );
}

/** The number of the place that fills `box`, over its upper left corner. */
export function PlaceNumber({
  box,
  picture,
  number,
}: {
  readonly box: Box;
  readonly picture: Size;
  readonly number: number;
}): ReactNode {
  return (
    <svg
      x={percent(box.left, picture.width)}
      y={percent(box.top, picture.height)}
      overflow="visible"
      className="staff-picture-number"
    >
      <rect />
      <text>{number}</text>
    </svg>
  );
}

/** What a pointer sizes the place by that fills `box`. */
export function SizeHandle({
  box,
  picture,
}: {
  readonly box: Box;
  readonly picture: Size;
}): ReactNode {
  const at = {
    cx: percent(box.left + box.width, picture.width),
    cy: percent(box.top + box.height, picture.height),
  };
  return (
    <g className="staff-picture-handle">
      <circle {...at} />
      <circle {...at} />
    </g>
  );
}
