#!/usr/bin/env bash
# Installs Provatia with its LTI tool as docs/installing.md says, and Canvas
# at another site beside it, and goes through the part of docs/lti-tool.md
# about Canvas. BUILD=<run> names the run of places/build.sh whose images it
# takes, CANVAS=<run> that of places/canvas/build.sh, or CANVAS=<directory> what
# it kept on this machine. The pages are operated by Playwright, whose packages
# pnpm installs.
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
work=$(mktemp -d)
mkdir -p "$KEPT/shots" "$KEPT/logs" "$KEPT/pages" "$work/certificates" "$work/canvas"
say() { echo; echo "=== $(date +%T) $*"; }
cd "$root" || exit
export BUILD PATH="$root/places/moodle/bin:$PATH"

say the machine
. /etc/os-release && echo "$PRETTY_NAME"
free -g | head -2
df -h / | tail -1

say the images of the runs "$BUILD" and "$CANVAS"
sudo rm -rf /usr/local/lib/android /opt/hostedtoolcache/CodeQL /usr/share/dotnet
gh run download "$BUILD" --repo "$GITHUB_REPOSITORY" --name kept-1 --dir "$work/build"
docker load --quiet < "$work/build/images.tar.gz"
rm -r "$work/build"
if [ ! -d "$CANVAS" ]; then
  gh run download "$CANVAS" --repo "$GITHUB_REPOSITORY" --name kept-1 --dir "$work/canvas-build" || exit
  CANVAS=$(dirname "$(find "$work/canvas-build" -name canvas.dump)")
  zstd --decompress --stdout "$CANVAS/canvas.tar.zst" | docker load --quiet
fi
cp "$CANVAS/canvas.dump" "$CANVAS/canvas.key" "$work/canvas/" || exit
rm -rf "$work/canvas-build"

say the authority, its certificates, and the names
domain=provatia.test
(
  cd "$work" || exit
  openssl req -x509 -newkey rsa:2048 -nodes -keyout authority.key -out authority.crt -days 2 -subj "/CN=Authority of the run" \
    -addext basicConstraints=critical,CA:TRUE -addext keyUsage=critical,keyCertSign,cRLSign
  certificate() {
    openssl req -newkey rsa:2048 -nodes -keyout "$1.key" -out "$1.request" -subj "/CN=$2"
    printf 'subjectAltName=%s\nextendedKeyUsage=serverAuth\n' "$3" > "$1.names"
    openssl x509 -req -in "$1.request" -CA authority.crt -CAkey authority.key -CAcreateserial -days 2 -out "$1.crt" -extfile "$1.names"
  }
  certificate provatia "exams.$domain" "DNS:exams.$domain,DNS:kernel.$domain,DNS:lti.$domain"
  certificate canvas canvas.campus.test DNS:canvas.campus.test
  cat provatia.crt authority.crt > certificates/fullchain.pem
  cp provatia.key certificates/privkey.pem
  cat canvas.crt authority.crt > canvas/server.pem
  cp canvas.key canvas/privkey.pem
) 2>&1 | grep -v '^[.+*-]*$'
sudo cp "$work/authority.crt" /usr/local/share/ca-certificates/authority-of-the-run.crt
sudo update-ca-certificates | tail -2
command -v certutil > /dev/null || { sudo apt-get install --yes --quiet libnss3-tools > "$KEPT/logs/apt.log" 2>&1 || tail -5 "$KEPT/logs/apt.log"; }
mkdir -p "$HOME/.pki/nssdb"
certutil -d "sql:$HOME/.pki/nssdb" -N --empty-password
certutil -d "sql:$HOME/.pki/nssdb" -A -t C,, -n authority-of-the-run -i "$work/authority.crt"
# Addresses kept for documentation: Canvas fetches nothing from those of a private network.
docker network create --subnet 203.0.113.0/24 campus > /dev/null
docker network create canvas > /dev/null
printf '203.0.113.1 kernel.%s exams.%s lti.%s\n203.0.113.11 canvas.campus.test\n' "$domain" "$domain" "$domain" | sudo tee -a /etc/hosts
cat /etc/ssl/certs/ca-certificates.crt > "$work/authorities.pem"
cp "$work/authorities.pem" "$work/canvas/authorities.pem"
cp "$here/tls.conf" "$work/canvas/tls.conf"
chmod -R a+rX "$work"

# An outbound proxy of the machine's own listens at 127.0.0.2:443, so that
# Docker cannot publish 443 at every address. Provatia takes another port, to
# which the address of its names leads.
export PROVATIA_HTTPS_PORT=8443
sudo "$(command -v node)" -e '
  const net = require("node:net");
  net.createServer((from) => {
    const to = net.connect(8443, "127.0.0.1");
    for (const [one, other] of [[from, to], [to, from]]) one.on("error", () => other.destroy()).pipe(other);
  }).listen(443, "203.0.113.1");' &

say Canvas, in the background
(
  encryption_key=$(cat "$work/canvas/canvas.key")
  docker run --detach --name canvas-postgres --network canvas --network-alias postgres -e POSTGRES_PASSWORD=sekret canvas-postgres
  docker run --detach --name canvas-redis --network canvas --network-alias redis redis:alpine
  until docker exec canvas-postgres pg_isready --username=postgres --host=127.0.0.1 > /dev/null; do sleep 0.5; done
  docker exec -i canvas-postgres pg_restore --username=postgres --dbname=postgres --create < "$work/canvas/canvas.dump"
  settings=(--network campus --add-host "lti.$domain:203.0.113.1" -e POSTGRES_PASSWORD=sekret -e "ENCRYPTION_KEY=$encryption_key"
    -e SSL_CERT_FILE=/etc/campus/authorities.pem -e PASSENGER_STARTUP_TIMEOUT=300 -e PASSENGER_MIN_INSTANCES=3
    -v "$work/canvas:/etc/campus:ro")
  docker create --name canvas "${settings[@]}" --ip 203.0.113.11 --network-alias canvas.campus.test \
    -v "$work/canvas/tls.conf:/usr/src/nginx/conf.d/tls.conf:ro" canvas-of-the-run
  docker network connect canvas canvas
  docker start canvas
  docker create --name canvas-jobs "${settings[@]}" --add-host canvas.campus.test:203.0.113.11 canvas-of-the-run bundle exec script/delayed_job run
  docker network connect canvas canvas-jobs
  docker start canvas-jobs
) > "$KEPT/logs/canvas-start.log" 2>&1 &

say installing Provatia
export PROVATIA_INSTALLATION_DIRECTORY=$work/provatia
installation/installation.sh install "$domain" "$work/certificates" 2>&1 | tail -4
cat > "$work/trust.yaml" <<YAML
services:
  platform:
    environment: { SSL_CERT_FILE: /etc/provatia/authorities.pem }
    volumes: ["$work/authorities.pem:/etc/provatia/authorities.pem:ro"]
  lti-tool:
    environment: { SSL_CERT_FILE: /etc/provatia/authorities.pem }
    volumes: ["$work/authorities.pem:/etc/provatia/authorities.pem:ro"]
    networks: { default: {}, campus: {} }
networks:
  campus: { external: true }
YAML
echo "COMPOSE_FILE=\$COMPOSE_FILE:$work/trust.yaml" >> "$work/provatia/installation.env"
installation/installation.sh compose up --detach 2>&1 | tail -2
installation/installation.sh add-lti-tool 2>&1 | tail -3
courses=$(installation/installation.sh compose run --rm --no-deps kernel tenant create --name "Example School, courses")
installation/installation.sh compose run --rm --no-deps kernel credential issue --tenant "$courses" \
  --scope content:read --scope deliveries:read --scope deliveries:write --scope attempts:read \
  --scope attempts:write --scope events:read --scope results:read > "$work/credential.txt"
installation/installation.sh compose run --rm --no-deps kernel credential issue --tenant "$courses" \
  --scope content:read --scope content:write --scope deliveries:read --scope deliveries:write > "$work/courses.txt"
installation/installation.sh compose run --rm --no-deps kernel credential issue --tenant "$courses" \
  --scope content:read --scope content:write --scope deliveries:read --scope deliveries:write --scope results:read --scope results:score \
  --even-if-another-starts-attempts > "$work/marker.txt"
(cd content/planets && zip -q -r "$work/planets.zip" .)
mkdir "$work/corrected" && cp -R content/planets/. "$work/corrected"
sed -i -e '/<qti-correct-response>/,/<\/qti-correct-response>/s/ChoiceC/ChoiceA/' "$work/corrected/items/item-2.xml"
# An annulled question needs a highest score, which the item delivered does not declare.
cp -R "$work/corrected" "$work/annullable"
sed -i -e 's/identifier="SCORE" cardinality="single" base-type="float"/& normal-maximum="1"/' "$work/annullable/items/item-2.xml"
(cd "$work/annullable" && zip -q -r "$work/planets-annullable.zip" .)
(cd "$work/corrected" && zip -q -r "$work/planets-corrected.zip" .)
(cd content/examination && zip -q -r "$work/examination.zip" .)
node places/package.mjs "$work/places.zip" 3600
for package in planets examination places; do
  curl --silent --show-error --fail-with-body "https://kernel.$domain/v1/packages" --header "Authorization: Bearer $(cat "$work/courses.txt")" \
    --header "Content-Type: application/zip" --data-binary "@$work/$package.zip" > "$work/$package.json"
  echo "$package ended with $?"
done

say Canvas
for _ in $(seq 60); do
  answer=$(curl --silent --max-time 300 --output "$work/login.html" --write-out '%{http_code}' https://canvas.campus.test/login/canvas)
  [ "$answer" = 200 ] && break
  sleep 5
done
echo "Canvas answers $answer"
tail -5 "$KEPT/logs/canvas-start.log" | cut -c1-300
[ "$answer" = 200 ] || { docker logs canvas 2>&1 | tail -60 | cut -c1-300; head -c 2000 "$work/login.html"; }

say the pages
(cd tools/end-to-end && pnpm exec playwright install-deps webkit) > "$KEPT/logs/webkit.log" 2>&1 || tail -5 "$KEPT/logs/webkit.log"
NODE_EXTRA_CA_CERTS=$work/authority.crt WORK=$work node places/canvas/drive.mjs
echo "ended with $?"

say the logs
for service in lti-tool kernel proxy; do
  installation/installation.sh compose logs --no-log-prefix "$service" > "$KEPT/logs/$service.log" 2>&1
done
docker logs canvas > "$KEPT/logs/canvas-server.log" 2>&1
docker logs canvas-jobs > "$KEPT/logs/canvas-jobs.log" 2>&1
docker exec canvas sh -c 'tail -c 20000000 log/production.log' > "$KEPT/logs/canvas-production.log" 2>&1
grep -v '"level":"info"' "$KEPT/logs/lti-tool.log" | cut -c1-700 | tail -60
free -m | head -2
