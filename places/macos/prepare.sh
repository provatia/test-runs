# Prepares a machine of macOS for the suites against a kernel, by sourcing
# this file from the root of the repository: PostgreSQL of Homebrew in the
# place of the container, the npm packages, the programs, compiled or taken
# from the run that PROGRAMS names, and VoiceOver, unless WITHOUT_VOICE_OVER
# is set.
# shellcheck shell=bash
root=$PWD
work=$(mktemp -d)
mkdir -p "$KEPT/logs"
say() { echo; echo "=== $(date +%T) $*"; }

say the machine
sw_vers
sysctl -n hw.ncpu hw.memsize
csrutil status
defaults read /Applications/Safari.app/Contents/Info CFBundleShortVersionString

say what it lacks
export HOMEBREW_NO_AUTO_UPDATE=1 HOMEBREW_NO_INSTALL_CLEANUP=1
brew install postgresql@17 > "$KEPT/logs/brew.log" 2>&1 &
brewing=$!
pnpm install --frozen-lockfile > "$KEPT/logs/pnpm.log" 2>&1 || tail -40 "$KEPT/logs/pnpm.log"
pnpm build > "$KEPT/logs/build.log" 2>&1 || tail -40 "$KEPT/logs/build.log"
echo "the npm packages are built at $(date +%T)"
wait $brewing || tail -40 "$KEPT/logs/brew.log"
PATH=$root/places/macos/bin:$(brew --prefix)/opt/postgresql@17/bin:$PATH
export PATH
data=$work/data
initdb --pgdata="$data" --username=provatia --pwfile=<(echo provatia) --auth=scram-sha-256 --encoding=UTF8 --locale=C > "$KEPT/logs/initdb.log" 2>&1
pg_ctl --pgdata="$data" --log="$KEPT/logs/postgres.log" --wait \
  --options="-p 5433 -c listen_addresses=127.0.0.1 -c unix_socket_directories=$work -c max_connections=300" start | tail -1
crates/provatia-platform/fonts/fetch-fonts.sh > "$KEPT/logs/fonts.log" 2>&1 || tail "$KEPT/logs/fonts.log"

say the programs
mkdir -p target/debug
if [ -n "${PROGRAMS:-}" ]; then
  gh run download "$PROGRAMS" --repo provatia/test-runs --name kept-1 --dir "$work/programs"
  tar -xzf "$work/programs/programs.tar.gz" -C target/debug
  PATH=$root/places/macos/built:$PATH
else
  CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --package provatia-kernel --package provatia-lti-tool --package provatia-platform \
    --package provatia-test-cat-engine --package provatia-test-learning-platform --package provatia-programmes \
    --package provatia-runtime-adapter > "$KEPT/logs/cargo.log" 2>&1 || tail -60 "$KEPT/logs/cargo.log"
  (cd target/debug && find . -maxdepth 1 -type f -perm -u+x | tar -czf "$KEPT/programs.tar.gz" -T -)
  PATH=$root/places/macos/built:$PATH
fi
ls -l target/debug | head -20

[ -z "${WITHOUT_VOICE_OVER:-}" ] || return 0
say VoiceOver
pnpm --filter @provatia/player exec guidepup setup --ci 2>&1 | tail -30
pnpm --filter @provatia/player exec guidepup install voiceover 2>&1 | tail -10
