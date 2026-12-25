# Media testing

`@provatia/media-testing` holds the PNG and WAVE encoders with which `conformance/generate-media.ts` draws and writes the committed images and sounds, and with which its test and those of the npm packages decode an image, or make an image or a sound of their own.

## Layout

| File | Holds |
|---|---|
| `src/png.ts` | Images drawn pixel by pixel, encoded as PNG files, and a PNG file decoded to its scanlines |
| `src/wave.ts` | Sounds sampled one byte at a time, encoded as WAVE files |
