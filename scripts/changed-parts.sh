#!/usr/bin/env bash
# Prints which parts of CI a change can alter, as the outputs of the job
# `changes` of .github/workflows/ci.yml, from the paths of the files changed on
# standard input. No path at all alters everything.
#
# Usage: git diff --name-only --no-renames <base> | scripts/changed-parts.sh
set -euo pipefail

# Documents, but for those that a test or a program reads.
DOCUMENTS='^openspec/|\.md$'
READ='^(conformance|content|crates|programmes)/|^docs/(kernel|platform)-api/|^docs/(installing|lti-tool|operating|player)\.md$|^openspec/specs/platform/access/'
# What the crates alone are built and tested with, and the npm packages alone.
CRATES='^(crates|tools/provatia-[^/]+)/|^(clippy|deny)\.toml$'
PACKAGES='^(packages|tools/(end-to-end|[a-z]+-testing))/|^(eslint|vitest)\.config\.[jt]s$'
# What of the crates the conformance report of the player is made with, and
# what of the npm packages the assessment platform takes into its pages.
OF_BOTH='^crates/provatia-(authoring|qti)/|^tools/provatia-conformance/|^packages/tokens/|/src/locales/'

paths=$(cat)
code=$(
  grep --extended-regexp --invert-match "$DOCUMENTS" <<<"$paths" || true
  grep --extended-regexp "$DOCUMENTS" <<<"$paths" | grep --extended-regexp "$READ" || true
)
of_both=$(grep --extended-regexp "$OF_BOTH" <<<"$code" || true)

# Whether some code changed that $1 does not match.
beside() {
  [ -n "$of_both" ] || grep --quiet --extended-regexp --invert-match "$1" <<<"$code"
}

if [ -z "$paths" ]; then
  printf '%s=true\n' code crates packages
else
  echo "code=$([ -n "$code" ] && echo true || echo false)"
  echo "crates=$([ -n "$code" ] && beside "$PACKAGES" && echo true || echo false)"
  echo "packages=$([ -n "$code" ] && beside "$CRATES" && echo true || echo false)"
fi
