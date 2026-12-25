# Media testing

`@provatia/media-testing` holds the PNG and WAVE encoders that the scripts of `content/` and `conformance/` use to draw and write the committed images and sounds, and that the tests of those scripts and of the npm packages use to decode an image or to make an image or a sound of their own.

## Layout

| File | Holds |
|---|---|
| `src/png.ts` | Images drawn pixel by pixel, encoded as PNG files, and a PNG file decoded to its scanlines |
| `src/wave.ts` | Sounds sampled one byte at a time, encoded as WAVE files |
