#!/usr/bin/env bash
# Installs, in the Playwright image the galleries' screenshots are taken in,
# the font the design tokens name for Arabic content that the image lacks:
# Noto Naskh Arabic (`font.family.arabic` of
# packages/tokens/tokens/primitive.tokens.json). Only its files are taken
# from Ubuntu's fonts-noto-core, whose other families would change the font
# every other screenshot falls back to. The Dockerfile beside it and the
# gallery job of CI run it, as root.
set -euo pipefail
apt-get update -qq
cd "$(mktemp -d)"
apt-get download fonts-noto-core=20201225-2
dpkg-deb --extract fonts-noto-core_*.deb .
install -m 644 -t /usr/share/fonts/truetype \
  usr/share/fonts/truetype/noto/NotoNaskhArabic-Regular.ttf \
  usr/share/fonts/truetype/noto/NotoNaskhArabic-Bold.ttf
fc-cache --force
