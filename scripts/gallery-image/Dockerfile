# The image the galleries' screenshots are taken in, which
# scripts/test-gallery.sh builds and runs: the Playwright image of the
# catalog's version, with the fonts install-fonts.sh adds.
FROM mcr.microsoft.com/playwright:v1.65.2-noble@sha256:d25b33f3d4d72b7cdc149823ebe8ced8df5d9cd2ceb543cfc92e1bfac071d2e5
COPY install-fonts.sh /tmp/install-fonts.sh
RUN /tmp/install-fonts.sh && rm /tmp/install-fonts.sh
