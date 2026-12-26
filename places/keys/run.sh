#!/usr/bin/env bash
# What becomes of an attempt in Safe Exam Browser whose page is loaded again,
# by when the browser gives the page its keys. The browser of macOS gives them
# to the page alone, some hundred milliseconds after the page begins, as
# macos/seb.sh measured, and empty strings until then: keys/drive.mjs stands
# in for it in Chrome and in WebKit.
# BUILD=<run> names the run of places/build.sh whose programs it serves.
# Its packages are those of pnpm and Playwright.
set -uo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
work=$(mktemp -d)
mkdir -p "$KEPT/shots" "$KEPT/logs" "$work/link"
say() { echo; echo "=== $(date +%T) $*"; }
cd "$root" || exit

say the programs of the run "$BUILD"
gh run download "$BUILD" --repo "$GITHUB_REPOSITORY" --name kept-1 --dir "$work/build"
docker import "$work/build/root.tar.gz" provatia-root > /dev/null && rm -r "$work/build"

say the authority and the names
exams=https://exams.provatia.test kernel=https://kernel.provatia.test
(
  cd "$work" || exit
  openssl req -x509 -newkey rsa:2048 -nodes -keyout authority.key -out authority.crt -days 2 -subj "/CN=Authority of the run" \
    -addext basicConstraints=critical,CA:TRUE -addext keyUsage=critical,keyCertSign,cRLSign
  openssl req -newkey rsa:2048 -nodes -keyout server.key -out server.request -subj "/CN=exams.provatia.test"
  printf 'subjectAltName=DNS:exams.provatia.test,DNS:kernel.provatia.test\nextendedKeyUsage=serverAuth\n' > server.names
  openssl x509 -req -in server.request -CA authority.crt -CAkey authority.key -CAcreateserial -days 2 -out server.crt -extfile server.names
  cat server.crt authority.crt > chain.pem
) 2>&1 | grep -v '^[.+*-]*$'
sudo cp "$work/authority.crt" /usr/local/share/ca-certificates/authority-of-the-run.crt
sudo update-ca-certificates | tail -1
command -v certutil > /dev/null || sudo apt-get install --yes --quiet libnss3-tools > "$KEPT/logs/apt.log" 2>&1
mkdir -p "$HOME/.pki/nssdb"
certutil -d "sql:$HOME/.pki/nssdb" -N --empty-password
certutil -d "sql:$HOME/.pki/nssdb" -A -t C,, -n authority-of-the-run -i "$work/authority.crt"
echo '127.0.0.1 exams.provatia.test kernel.provatia.test' | sudo tee -a /etc/hosts
export NODE_EXTRA_CA_CERTS=$work/authority.crt STATE=$work/state.json

say the services
docker run --detach --name database --publish 127.0.0.1:5439:5432 -e POSTGRES_USER=provatia -e POSTGRES_PASSWORD=provatia -e POSTGRES_DB=provatia \
  "$(sed -n 's/^ *image: \(postgres:.*\)/\1/p' installation/compose.yaml | head -1)" > /dev/null
until docker exec database psql --username=provatia --host=127.0.0.1 --command='CREATE DATABASE provatia_platform' > /dev/null 2>&1; do sleep 0.5; done
sudo "$(command -v node)" places/proxy.mjs "$work/chain.pem" "$work/server.key" 443 exams.provatia.test=8082 kernel.provatia.test=8080 > "$KEPT/logs/requests.log" 2>&1 &
docker run --detach --name services --network host --add-host exams.provatia.test:127.0.0.1 --add-host kernel.provatia.test:127.0.0.1 \
  --volume "$root/places/services:/services:ro" --volume "$work/link:/link" --volume /etc/ssl/certs/ca-certificates.crt:/authorities.pem:ro \
  -e SSL_CERT_FILE=/authorities.pem -e CURL_CA_BUNDLE=/authorities.pem -e DATABASE=postgres://provatia:provatia@127.0.0.1:5439 \
  provatia-root /bin/bash /services/serve.sh "$exams" "$kernel" /link > /dev/null
for _ in $(seq 120); do [ -e "$work/link/link" ] && break; sleep 0.5; done
staff() { node places/provatia.mjs "$@"; }
staff enrol "$exams" "$(cat "$work/link/link")" rina@example.org || docker logs services 2>&1 | tail -20
node places/package.mjs "$work/places.zip" && staff import "$work/places.zip"
staff draft taken places-en 40 '{"safe_exam_browser":true}'
staff keys taken "$(printf 'the browser of this run' | sha256sum | cut -d' ' -f1)"
staff publish taken

say the attempts
node places/keys/drive.mjs "$(printf 'the browser of this run' | sha256sum | cut -d' ' -f1)"
echo "ended with $?"
docker logs services > "$KEPT/logs/services.log" 2>&1
