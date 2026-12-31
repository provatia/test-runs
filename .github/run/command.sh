#!/usr/bin/env bash
# Runs the command, and prints how it ended in the form github-run.sh reads.
# What the command prints goes out packed at its end, a tenth of its size,
# since all of us read it over one line.
#
# A command that prints nothing for 15 minutes while its machine stands idle
# has hung: it is ended, and what still ran is printed, since nobody can look
# into the machine.
run=$(dirname "$0")
silence=${SILENCE:-900}
echo "github-run: the command begins"
# The machines share the tests of `cargo test`. Where they share broken lines
# instead, each line meets every test, or it would be called missed; and a
# command that names SHARD says itself what each machine does, whole.
if [ "$SHARDS" -gt 1 ] && ! grep -q 'mutants\|SHARD' "$run/command"; then
  export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER=$run/one-share.sh
fi
begun=$SECONDS
printed=$(mktemp)

finish() {
  echo "github-run: the log, packed"
  gzip --best --stdout "$printed" | base64 --wrap 4000
  echo "github-run: the log ends"
  echo "github-run: the command ended with $1 after $((SECONDS - begun)) s"
  exit "$1"
}

setsid bash "$run/command" > "$printed" 2>&1 &
command=$!
# The runner says so before it kills a run that is cancelled.
trap 'finish 130' INT TERM
while sleep 10; do
  [ $(($(date +%s) - $(stat -c %Y "$printed"))) -gt "$silence" ] || continue
  awk '{ exit !($2 < 1) }' /proc/loadavg || continue
  {
    echo "github-run: nothing was printed for $silence s and the machine stands idle, so the command is ended. This still ran:"
    # shellcheck disable=SC2009 # It prints every process but those of the system.
    ps -eo pid,ppid,etime,time,args --forest | grep -v "\[" | tail -n 60 | cut -c1-220
  } >> "$printed"
  kill -KILL -- "-$command"
  break
done &
watch=$!
wait "$command" 2>/dev/null
status=$?
kill "$watch" 2>/dev/null
finish "$status"
