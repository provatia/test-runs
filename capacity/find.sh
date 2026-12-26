#!/usr/bin/env bash
# find.sh <run> <program>:<experiment>,<experiment>+<program>:<experiment> ...
# runs, one group to a machine, the experiments of the machine's shard one
# after the other, with the images that the run built.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
built=$1
shift
groups=("$@")
group=${groups[$((SHARD - 1))]}
"$here/machine.sh"
"$here/images.sh" load "$built"
cargo build --release --quiet --manifest-path "$here/load/Cargo.toml"
sudo sysctl -q -w net.ipv4.ip_local_port_range="1024 65535" net.core.somaxconn=4096 net.ipv4.tcp_tw_reuse=1
sudo modprobe sch_netem || {
  sudo apt-get install -q -y "linux-modules-extra-$(uname -r)" >/dev/null
  sudo modprobe sch_netem
}
# The profiler of the machine's own Linux, which only a few experiments use.
if [[ $group == *profile* ]]; then
  sudo apt-get install -q -y "linux-tools-$(uname -r)" >/dev/null
  sudo perf --version
fi
ulimit -n "$(ulimit -H -n)"
echo "open files: $(ulimit -n)"
ended=0
for of_program in ${group//+/ }; do
  program=${of_program%%:*}
  list=${of_program#*:}
  for experiment in ${list//,/ }; do
    echo "== $program $experiment on shard $SHARD of $SHARDS"
    begun=$SECONDS status=0
    node "$here/$program.ts" "$experiment" || status=$?
    docker ps --all --format '{{.Names}} {{.Status}}'
    for name in $(docker ps --all --format '{{.Names}}' | grep -v k6); do
      docker logs "$name" >"$KEPT/$program-$experiment-$name.log" 2>&1 || true
    done
    echo "== $program $experiment ended with $status after $((SECONDS - begun)) s"
    [ "$status" = 0 ] || ended=$status
  done
done
# What Docker gives a container that asks for nothing.
database=$(docker ps --quiet --filter name=postgres | head -n 1)
docker exec "$database" sh -c 'echo "open files of a container: $(ulimit -S -n) of $(ulimit -H -n)"' || true
exit "$ended"
