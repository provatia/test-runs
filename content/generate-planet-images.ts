/**
 * Draws the two images of the planets package, so that the package
 * contains no third-party material: `mars.png`, the planet the first item
 * shows, and `starfield.png`, the background its stylesheet refers to. Every
 * run draws the same pixels, which `test/generate-planet-images.test.ts`
 * compares with the committed images.
 *
 * Usage: `pnpm generate-planet-images`
 */
import { writeFileSync } from "node:fs";

import { type Color, type DrawnImage, png } from "@provatia/media-testing/png";

/** The directory the images are written to. */
const IMAGES = new URL("planets/images/", import.meta.url);

/** The width and height of `mars.png`, in pixels. */
const MARS_SIZE = 160;

/** The width of `starfield.png`, in pixels. */
const STARFIELD_WIDTH = 320;

/** The height of `starfield.png`, in pixels. */
const STARFIELD_HEIGHT = 160;

/** An image of the planets package, and how it is drawn. */
interface PlanetImage extends DrawnImage {
  /** The file's name under `planets/images/`. */
  readonly file: string;
}

/** The colour of empty space in both images. */
const SPACE: Color = [10, 12, 32];

/** A sphere lit from the upper left. */
function mars(x: number, y: number): Color {
  const radius = 64;
  const dx = (x - MARS_SIZE / 2) / radius;
  const dy = (y - MARS_SIZE / 2) / radius;
  const distance = dx * dx + dy * dy;
  if (distance > 1) {
    return SPACE;
  }
  const dz = Math.sqrt(1 - distance);
  const light = Math.max(0, (-dx - dy + dz) / Math.sqrt(3));
  const shade = 0.25 + 0.75 * light;
  return [
    Math.round(196 * shade),
    Math.round(74 * shade),
    Math.round(30 * shade),
  ];
}

/**
 * Stars at positions drawn from the Park–Miller generator, whose products stay
 * below 2^53 and so are exact in JavaScript numbers.
 */
function starfield(): (x: number, y: number) => Color {
  const stars = new Map<number, number>();
  let state = 20260105;
  const next = () => {
    state = (state * 16807) % 2147483647;
    return state;
  };
  for (let index = 0; index < 120; index += 1) {
    stars.set(
      next() % (STARFIELD_WIDTH * STARFIELD_HEIGHT),
      140 + (next() % 116),
    );
  }
  return (x, y) => {
    const brightness = stars.get(y * STARFIELD_WIDTH + x);
    return brightness === undefined
      ? SPACE
      : [brightness, brightness, brightness];
  };
}

/** The images of the planets package. */
export const PLANET_IMAGES: readonly PlanetImage[] = [
  { file: "mars.png", width: MARS_SIZE, height: MARS_SIZE, colorAt: mars },
  {
    file: "starfield.png",
    width: STARFIELD_WIDTH,
    height: STARFIELD_HEIGHT,
    colorAt: starfield(),
  },
];

if (import.meta.main) {
  for (const image of PLANET_IMAGES) {
    writeFileSync(new URL(image.file, IMAGES), png(image));
  }
}
