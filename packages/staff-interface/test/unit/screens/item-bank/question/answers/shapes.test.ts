/** The shapes of the places of a picture. */
import { expect, test } from "vitest";

import {
  boxOf,
  movedTo,
  newShape,
  percentOf,
  rescaled,
  type Shape,
  sizedTo,
} from "../../../../../../src/screens/item-bank/question/answers/shapes.ts";

const PICTURE = { width: 201, height: 99 };
const SHAPES: readonly Shape[] = [
  newShape("rectangle", PICTURE),
  newShape("circle", PICTURE),
  {
    shape: "outline",
    corners: [
      [10, 10],
      [60, 12],
      [30, 50],
    ],
  },
];

test("a place stays within its picture wherever it is moved, and however it is sized", () => {
  for (const shape of SHAPES) {
    for (const far of [-1e6, -0.4, 0, 37.5, 1e6]) {
      for (const changed of [
        movedTo(shape, { left: far, top: -far }, PICTURE),
        sizedTo(shape, { width: far }, PICTURE),
        sizedTo(shape, { width: far, height: far }, PICTURE),
      ]) {
        const { left, top, width, height } = boxOf(changed);
        expect([left, top, width, height].every(Number.isInteger)).toBe(true);
        expect(Math.min(left, top)).toBeGreaterThanOrEqual(0);
        expect(Math.min(width, height)).toBeGreaterThan(0);
        expect(left + width).toBeLessThanOrEqual(PICTURE.width);
        expect(top + height).toBeLessThanOrEqual(PICTURE.height);
      }
    }
  }
});

test("a circle has the width or the height that was entered as its diameter", () => {
  const [, circle] = SHAPES;
  for (const size of [{ width: 40 }, { height: 40 }]) {
    expect(circle && sizedTo(circle, size, PICTURE)).toMatchObject({
      radius: 20,
    });
  }
});

/** platform/staff-interface/questions#Circle on a low picture */
test("a circle grows and shrinks by a pixel at a time", () => {
  const circle: Shape = { shape: "circle", x: 50, y: 50, radius: 20 };
  expect(
    [39, 41].map((width) => sizedTo(circle, { width }, PICTURE)),
  ).toMatchObject([{ radius: 19 }, { radius: 21 }]);
});

test("an outline keeps its form on another picture, and is a rectangle where it would be a line", () => {
  const [, , outline = newShape("circle", PICTURE)] = SHAPES;
  expect(rescaled(outline, PICTURE, { width: 402, height: 198 })).toEqual({
    shape: "outline",
    corners: [
      [20, 20],
      [120, 24],
      [60, 100],
    ],
  });
  const flat: Shape = {
    shape: "outline",
    corners: [
      [10, 10],
      [60, 12],
      [30, 14],
    ],
  };
  expect(rescaled(flat, PICTURE, { width: 201, height: 9 })).toEqual({
    shape: "rectangle",
    left: 10,
    top: 1,
    width: 50,
    height: 1,
  });
});

test("an outline that is moved keeps its form", () => {
  const [, , outline] = SHAPES;
  expect(outline && movedTo(outline, { left: 0, top: 200 }, PICTURE)).toEqual({
    shape: "outline",
    corners: [
      [0, 59],
      [50, 61],
      [20, 99],
    ],
  });
});

test("a whole percent that was entered is shown again, and each percent shown names its pixel", () => {
  for (const side of [101, 640, 1023, 2000, 9999]) {
    for (let percent = 0; percent <= 100; percent += 1) {
      expect(percentOf(Math.round((side * percent) / 100), side)).toBe(percent);
    }
    for (let pixels = 0; pixels <= side; pixels += 7) {
      const shown = percentOf(pixels, side);
      expect(Math.round((shown * side) / 100)).toBe(pixels);
    }
  }
});
