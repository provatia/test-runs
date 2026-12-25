#!/usr/bin/env bash
# Installs the packages of the system that the command needs, and fetches
# what one of them reads.
set -euxo pipefail
if [ "$RUST" = true ]; then
  sudo apt-get update
  sudo apt-get install --yes --no-install-recommends libxml2-utils
  conformance/fetch-sources.sh
fi
# A command of cargo alone opens no browser, though it needs the npm packages
# where `pnpm test-with-kernel` runs it.
if [ "$NPM" = true ] && ! grep -q -x -E '(pnpm test-with-kernel )?cargo [^;&|]*' "$(dirname "$0")/command"; then
  # Firefox and WebKit only for the player, whose suites alone open them, as
  # in ci.yml: they take 160 packages of the system, for which a machine
  # waited out its 10 minutes.
  browsers=(chromium)
  if grep -q -E 'player|--recursive|pnpm (run )?test( |$)' "$(dirname "$0")/command"; then
    browsers+=(firefox webkit)
  fi
  pnpm exec playwright install --with-deps "${browsers[@]}"
fi
# The release of cargo-deny that ci.yml checks with, by the digest it states.
if grep -q -E 'pnpm (run )?check|cargo deny|check\.sh' "$(dirname "$0")/command"; then
  version=$(sed -n 's/^ *version=\(0\.[0-9.]*\)$/\1/p' .github/workflows/ci.yml .github/actions/*/action.yml | head -n 1)
  digest=$(sed -n 's/^ *x86_64) digest=\([0-9a-f]*\) ;;$/\1/p' .github/workflows/ci.yml .github/actions/*/action.yml | head -n 1)
  name=cargo-deny-$version-x86_64-unknown-linux-musl
  curl --proto '=https' --tlsv1.2 --retry 5 --retry-all-errors --location --silent --show-error --fail --output "/tmp/$name.tar.gz" \
    "https://github.com/EmbarkStudios/cargo-deny/releases/download/$version/$name.tar.gz"
  echo "$digest  /tmp/$name.tar.gz" | sha256sum --check
  tar --extract --gzip --file "/tmp/$name.tar.gz" --directory "$HOME/.cargo/bin" --strip-components 1 "$name/cargo-deny"
fi
