#!/usr/bin/env bash
# Says what the machine is, and leaves it without the containers it came with.
set -euo pipefail
running=$(docker ps --quiet)
[ -z "$running" ] || docker rm --force $running >/dev/null
lscpu | grep -E 'Model name|^CPU\(s\)|Thread|Core|Socket|L3|MHz|Hypervisor' || true
lscpu --extended || true
free -m
df -h / | tail -n 1
docker version --format 'Docker {{.Server.Version}}'
docker compose version
uname -r
