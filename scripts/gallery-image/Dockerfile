# The image the galleries' screenshots are taken in, which
# scripts/test-gallery.sh builds and runs: the Playwright image of the
# catalog's version, and the font that the design tokens name for Arabic
# content and that it lacks, Noto Naskh Arabic (`font.family.arabic` of
# packages/tokens/tokens/primitive.tokens.json). Only its files are taken from
# Ubuntu's fonts-noto-core, whose other families would change the font that
# every other screenshot falls back to.
FROM mcr.microsoft.com/playwright:v1.65.2-noble@sha256:d25b33f3d4d72b7cdc149823ebe8ced8df5d9cd2ceb543cfc92e1bfac071d2e5
RUN cd "$(mktemp --directory)" \
  && apt-get update -qq \
  && apt-get download fonts-noto-core=20201225-2 \
  && dpkg-deb --extract fonts-noto-core_*.deb . \
  && install -m 644 -t /usr/share/fonts/truetype \
    usr/share/fonts/truetype/noto/NotoNaskhArabic-Regular.ttf \
    usr/share/fonts/truetype/noto/NotoNaskhArabic-Bold.ttf \
  && fc-cache --force
