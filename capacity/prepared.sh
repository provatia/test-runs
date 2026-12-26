#!/usr/bin/env bash
# prepared.sh <script> <argument>...: does on a bare machine what the machines
# of x86 have done for them, and then runs the script.
set -euo pipefail
cd "$(dirname "$0")/.."
begun=$SECONDS
pnpm install --frozen-lockfile >/dev/null
crates/provatia-platform/fonts/fetch-fonts.sh >/dev/null
pnpm build >/dev/null
pnpm exec playwright install --with-deps chromium >/dev/null
echo "the machine was prepared after $((SECONDS - begun)) s"
exec pnpm exec bash "$@"
