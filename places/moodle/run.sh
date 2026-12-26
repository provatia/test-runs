#!/usr/bin/env bash
# Installs Provatia with its LTI tool as docs/installing.md says, and Moodle
# at another site beside it, and goes through docs/lti-tool.md as a newcomer
# does. BUILD=<run> names the run of places/build.sh whose images it takes.
# The tests of the courses are packages of content/ and of places/package.mjs,
# and Moodle's pages are operated by Playwright, whose packages pnpm installs.
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
work=$(mktemp -d)
mkdir -p "$KEPT/shots" "$KEPT/logs" "$KEPT/pages" "$work/certificates"
say() { echo; echo "=== $(date +%T) $*"; }
cd "$root" || exit

say the machine
. /etc/os-release && echo "$PRETTY_NAME"
docker version --format 'Docker {{.Server.Version}}'
google-chrome --version
real_docker=$(command -v docker)
[ "$real_docker" = /usr/bin/docker ] || echo "docker is at $real_docker"
export BUILD PATH="$here/bin:$PATH"

say the images of the run "$BUILD"
gh run download "$BUILD" --repo "$GITHUB_REPOSITORY" --name kept-1 --dir "$work/build"
docker load --quiet < "$work/build/images.tar.gz"
rm -r "$work/build"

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
  certificate moodle moodle.campus.test DNS:moodle.campus.test
  cat provatia.crt authority.crt > certificates/fullchain.pem
  cp provatia.key certificates/privkey.pem
) 2>&1 | grep -v '^[.+*-]*$'
sudo cp "$work/authority.crt" /usr/local/share/ca-certificates/authority-of-the-run.crt
sudo update-ca-certificates | tail -2
command -v certutil > /dev/null || { sudo apt-get install --yes --quiet libnss3-tools > "$KEPT/logs/apt.log" 2>&1 || tail -5 "$KEPT/logs/apt.log"; }
mkdir -p "$HOME/.pki/nssdb"
certutil -d "sql:$HOME/.pki/nssdb" -N --empty-password
certutil -d "sql:$HOME/.pki/nssdb" -A -t C,, -n authority-of-the-run -i "$work/authority.crt"
docker network create --subnet 172.30.0.0/24 campus > /dev/null
printf '172.30.0.1 kernel.%s exams.%s lti.%s\n172.30.0.10 moodle.campus.test\n' "$domain" "$domain" "$domain" | sudo tee -a /etc/hosts

# An outbound proxy of the machine's own listens at 127.0.0.2:443, so that
# Docker cannot publish 443 at every address. Provatia takes another port, to
# which the address of its names leads.
export PROVATIA_HTTPS_PORT=8443
sudo "$(command -v node)" -e '
  const net = require("node:net");
  net.createServer((from) => {
    const to = net.connect(8443, "127.0.0.1");
    for (const [one, other] of [[from, to], [to, from]]) one.on("error", () => other.destroy()).pipe(other);
  }).listen(443, "172.30.0.1");' &

say Moodle, in the background
(
  mkdir "$work/moodle-image" && cd "$work/moodle-image" || exit
  curl --silent --show-error --fail --location --output moodle.tgz https://download.moodle.org/download.php/direct/stable503/moodle-5.3.2.tgz
  published=$(curl --silent --show-error --fail --location https://download.moodle.org/download.php/direct/stable503/moodle-5.3.2.tgz.sha256 | grep -o -E '[0-9a-f]{64}')
  sha256sum --check <<<"$published  moodle.tgz" || exit
  tar -xzf moodle.tgz && rm moodle.tgz
  cp "$here/site.conf" "$here/uploads.ini" "$here/config.php" "$here/Dockerfile" .
  cp "$work/authority.crt" . && cat "$work/moodle.crt" "$work/authority.crt" > server.pem && cp "$work/moodle.key" privkey.pem
  docker build --quiet --tag moodle-of-the-run .
  docker run --detach --name moodle-db --network campus -e POSTGRES_USER=moodle -e POSTGRES_PASSWORD=moodle -e POSTGRES_DB=moodle \
    "$(sed -n 's/^ *image: \(postgres:.*\)/\1/p' "$root/installation/compose.yaml" | head -1)"
  docker run --detach --name moodle --network campus --ip 172.30.0.10 --network-alias moodle.campus.test \
    --add-host "lti.$domain:172.30.0.1" moodle-of-the-run
  until docker exec moodle-db pg_isready --username=moodle --host=127.0.0.1 > /dev/null; do sleep 0.5; done
  docker exec --user www-data moodle php /var/www/html/admin/cli/install_database.php --agree-license --adminuser=admin \
    --adminpass='Kampus-2026!' --adminemail=admin@campus.test --fullname="Campus" --shortname=campus
  docker exec moodle php -r 'echo "PHP ", PHP_VERSION, "\n";'
  touch "$work/moodle-is-ready"
) > "$KEPT/logs/moodle-install.log" 2>&1 &

say installing Provatia
export PROVATIA_INSTALLATION_DIRECTORY=$work/provatia
installation/installation.sh install "$domain" "$work/certificates"
echo "ended with $?"
customer=$'Example School\nRina Halim\nrina@example.org\n'
say a customer, as the guide says, where the certificate is of an authority of the institution
installation/installation.sh new-customer <<<"${customer%$'\n'}"
echo "ended with $?"
installation/installation.sh compose logs --no-log-prefix platform 2>&1 | tail -5 | cut -c1-400

say the services trust the authority: SSL_CERT_FILE
cat /etc/ssl/certs/ca-certificates.crt > "$work/authorities.pem"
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
chmod a+r "$work/authorities.pem" && chmod a+x "$work"
echo "COMPOSE_FILE=\$COMPOSE_FILE:$work/trust.yaml" >> "$work/provatia/installation.env"
installation/installation.sh compose up --detach
installation/installation.sh new-customer <<<"${customer%$'\n'}"
echo "ended with $?"

say the LTI tool
installation/installation.sh add-lti-tool
echo "ended with $?"
curl --silent --show-error "https://lti.$domain/configuration"
echo

say the tenant of the courses, word for word
courses=$(installation/installation.sh compose run --rm --no-deps kernel tenant create --name "Example School, courses")
echo "the tenant is $courses"
installation/installation.sh compose run --rm --no-deps kernel credential issue --tenant "$courses" \
  --scope content:read --scope deliveries:read --scope deliveries:write --scope attempts:read \
  --scope attempts:write --scope events:read --scope results:read > "$work/credential.txt"
echo "ended with $?, $(wc -c < "$work/credential.txt") bytes in credential.txt"
installation/installation.sh compose run --rm --no-deps kernel credential issue --tenant "$courses" \
  --scope content:read --scope content:write --scope deliveries:read --scope deliveries:write > "$work/courses.txt"
echo "ended with $?, $(wc -c < "$work/courses.txt") bytes in courses.txt"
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
diff content/planets/items/item-2.xml "$work/annullable/items/item-2.xml"
(cd "$work/corrected" && zip -q -r "$work/planets-corrected.zip" .)
(cd content/examination && zip -q -r "$work/examination.zip" .)
node places/package.mjs "$work/places.zip" 3600
say storing a test, word for word, in a shell that has not read the settings
(
  cd "$work" || exit
  set +u
  curl --fail-with-body "$PROVATIA_KERNEL_PUBLIC_URL/v1/packages" --header "Authorization: Bearer $(cat courses.txt)" \
    --header "Content-Type: application/zip" --data-binary @planets.zip
  echo "ended with $?"
)
for package in planets examination places; do
  curl --silent --show-error --fail-with-body "https://kernel.$domain/v1/packages" --header "Authorization: Bearer $(cat "$work/courses.txt")" \
    --header "Content-Type: application/zip" --data-binary "@$work/$package.zip" > "$work/$package.json"
  echo "$package ended with $?"
done

say Moodle
for _ in $(seq 300); do [ -e "$work/moodle-is-ready" ] && break; sleep 1; done
tail -5 "$KEPT/logs/moodle-install.log"
curl --silent --show-error --output /dev/null --write-out 'Moodle answers %{http_code}\n' https://moodle.campus.test/login/index.php
cat > "$work/people.csv" <<'CSV'
username,password,firstname,lastname,email,course1,role1
tari,Pengajar-2026!,Tari,Lestari,tari@campus.test,SAINS,editingteacher
budi,Pelajar-2026!,Budi,Santoso,budi@campus.test,SAINS,student
citra,Pelajar-2026!,Citra,Dewi,citra@campus.test,SAINS,student
CSV
printf 'shortname,fullname,category\nSAINS,Sains kelas 11,1\n' > "$work/courses.csv"
docker cp --quiet "$work/people.csv" moodle:/tmp/people.csv
docker cp --quiet "$work/courses.csv" moodle:/tmp/courses.csv
docker exec moodle chmod a+r /tmp/people.csv /tmp/courses.csv
docker exec --user www-data moodle php /var/www/html/public/admin/tool/uploadcourse/cli/uploadcourse.php --mode=createnew \
  --updatemode=nothing --file=/tmp/courses.csv --delimiter=comma | tail -6
docker exec --user www-data moodle php /var/www/html/public/admin/tool/uploaduser/cli/uploaduser.php --file=/tmp/people.csv \
  --delimiter_name=comma | tail -12

say the pages
(cd tools/end-to-end && pnpm exec playwright install-deps webkit) > "$KEPT/logs/webkit.log" 2>&1 || tail -5 "$KEPT/logs/webkit.log"
NODE_EXTRA_CA_CERTS=$work/authority.crt WORK=$work node places/moodle/drive.mjs
echo "ended with $?"

say the logs
installation/installation.sh compose logs --no-log-prefix lti-tool > "$KEPT/logs/lti-tool.log" 2>&1
installation/installation.sh compose logs --no-log-prefix kernel > "$KEPT/logs/kernel.log" 2>&1
installation/installation.sh compose logs --no-log-prefix proxy > "$KEPT/logs/proxy.log" 2>&1
docker logs moodle > "$KEPT/logs/moodle.log" 2>&1
grep -v '"level":"info"' "$KEPT/logs/lti-tool.log" | cut -c1-600 | tail -40
grep -i 'php\|error' "$KEPT/logs/moodle.log" | grep -v 'GET\|POST' | cut -c1-300 | tail -20
