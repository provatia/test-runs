#!/usr/bin/env bash
# Takes away what a piece of work of several.sh leaves on an Ubuntu machine of
# GitHub, which nobody else uses: every container with its volumes and
# networks, the way to Provatia's port, the names, and the trust in the
# authority. The images stay.
set -uo pipefail
[ "${GITHUB_ACTIONS:-}" = true ] || { echo "this is no machine of GitHub's"; exit 1; }
docker ps --all --quiet | xargs --no-run-if-empty docker rm --force --volumes > /dev/null
docker volume ls --quiet | xargs --no-run-if-empty docker volume rm --force > /dev/null
docker network prune --force > /dev/null
sudo pkill -f 'listen\(443, "172\.30\.0\.1"\)'
sudo sed -i '/\.test$/d' /etc/hosts
sudo rm -f /usr/local/share/ca-certificates/authority-of-the-run.crt
sudo update-ca-certificates --fresh | tail -1
rm -rf "$HOME/.pki/nssdb"
docker ps --all; docker network ls; docker volume ls
df -h / | tail -1
