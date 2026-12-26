#!/usr/bin/env bash
# Builds Canvas from the newest release in its maker's repository, as the image
# its maker publishes is of 2019, sets its database up, and keeps both. The
# branch `prod` there does not build: a page of it takes a package,
# @instructure/platform-alerts, that its package.json does not name.
set -uo pipefail
work=$(mktemp -d)
mkdir -p "$KEPT/logs"
say() { echo; echo "=== $(date +%T) $*"; }
say the machine
df -h / | tail -1
nproc && free -g | head -2
sudo rm -rf /usr/local/lib/android /opt/hostedtoolcache/CodeQL /usr/share/dotnet

say the source
git clone --quiet --depth 1 --branch release/2026-05-20.143 https://github.com/instructure/canvas-lms "$work/canvas" 2> /dev/null
cd "$work/canvas" || exit
git log -1 --format='%H %cs %s'
cp docker-compose/config/*.yml config/
rm config/selenium.yml config/consul.yml config/vault.yml
sed -i 's/^development:/production:/' config/dynamic_settings.yml
printf 'production:\n  domain: canvas.campus.test\n  ssl: true\n' > config/domain.yml
printf 'production:\n  address: 127.0.0.1\n  port: 1025\n  domain: canvas.campus.test\n  outgoing_address: canvas@canvas.campus.test\n  default_name: Canvas\n' > config/outgoing_mail.yml
printf 'production:\n  storage: local\n  path_prefix: tmp/files\n' > config/file_store.yml
# The keys of the example have 512 bits, which no library of today takes.
node -e '
  const { generateKeyPairSync } = require("node:crypto"), { readFileSync, writeFileSync } = require("node:fs");
  const file = "config/dynamic_settings.yml";
  let settings = readFileSync(file, "utf8");
  for (const [name, kid] of [["past", "2026-10-01T00:00:00Z"], ["present", "2026-11-01T00:00:00Z"], ["future", "2026-12-01T00:00:00Z"]]) {
    const key = generateKeyPairSync("rsa", { modulusLength: 2048 }).privateKey.export({ format: "jwk" });
    settings = settings.replace(new RegExp(`(jwk-${name}.json: ).*`), (_, before) => `${before}\x27${JSON.stringify({ ...key, kid, alg: "RS256", use: "sig" })}\x27`);
  }
  writeFileSync(file, settings);'
grep -c '"kid":"2026-' config/dynamic_settings.yml

# config/database.yml asks for the password as the assets are compiled too.
key=$(head -c 20 /dev/urandom | od -An -tx1 | tr -d ' \n')
awk -v key="$key" '/^RUN yarn install/ { print "ENV POSTGRES_PASSWORD=sekret ENCRYPTION_KEY=" key } { print }' Dockerfile.production > "$work/Dockerfile"
cp "$work/Dockerfile" Dockerfile.production
grep -q '^ENV POSTGRES_PASSWORD=sekret ENCRYPTION_KEY=[0-9a-f]\{40\}$' Dockerfile.production || { echo "the password did not get into the Dockerfile"; exit 1; }

say the image
(while sleep 20; do free -m | sed -n 2p; done > "$KEPT/logs/canvas-memory.log") &
time docker build --progress=plain --file Dockerfile.production --tag canvas-of-the-run . > "$KEPT/logs/canvas-image.log" 2>&1 || { tail -150 "$KEPT/logs/canvas-image.log" | cut -c1-400; tail -12 "$KEPT/logs/canvas-memory.log"; exit 1; }
docker build --quiet --tag canvas-postgres docker-compose/postgres
docker images | head

say the database
docker network create canvas > /dev/null
docker run --detach --name canvas-postgres --network canvas --network-alias postgres -e POSTGRES_PASSWORD=sekret canvas-postgres
docker run --detach --name canvas-redis --network canvas --network-alias redis redis:alpine
until docker exec canvas-postgres pg_isready --username=postgres --host=127.0.0.1 > /dev/null; do sleep 0.5; done
docker run --rm --network canvas -e POSTGRES_PASSWORD=sekret -e ENCRYPTION_KEY="$(head -c 20 /dev/urandom | od -An -tx1 | tr -d ' \n' | tee "$KEPT/canvas.key")" \
  -e CANVAS_LMS_ADMIN_EMAIL=admin@campus.test -e CANVAS_LMS_ADMIN_PASSWORD='Kampus-2026!' -e CANVAS_LMS_ACCOUNT_NAME=Campus \
  -e CANVAS_LMS_STATS_COLLECTION=opt_out canvas-of-the-run bundle exec rake db:initial_setup > "$KEPT/logs/canvas-database.log" 2>&1
echo "ended with $?"
tail -5 "$KEPT/logs/canvas-database.log"
docker exec canvas-postgres pg_dump --username=postgres --format=custom canvas_production > "$KEPT/canvas.dump"
docker rm --force --volumes canvas-postgres canvas-redis > /dev/null
docker network rm canvas > /dev/null

say what is kept
docker save canvas-of-the-run canvas-postgres redis:alpine | zstd -T0 -q > "$KEPT/canvas.tar.zst"
ls -l "$KEPT"
df -h / | tail -1
