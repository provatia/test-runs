#!/usr/bin/env bash
# Starts an installation on a machine of macOS or Ubuntu as docs/installing.md
# has it: the kernel and the assessment platform behind nginx, over HTTPS under
# two names of one domain, with a certificate authority of its own. In front of
# nginx stands line.mjs, which a scenario makes slow, silent, or dead. What the
# scenarios need of it stands in $PHONES_WORK/installation.json.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${PHONES_WORK:=/tmp/phones}"
export PHONES_WORK
domain=sekolah.test
mkdir -p "$PHONES_WORK/objects" "$PHONES_WORK/logs" "$PHONES_WORK/tls"
logs=$PHONES_WORK/logs
tls=$PHONES_WORK/tls
mac=$([ "$(uname)" = Darwin ] && echo yes || true)

wait_for() {
  local deadline=$((SECONDS + $1))
  shift
  until "$@"; do
    ((SECONDS < deadline)) || { echo "not in time: $*" >&2; tail -n 14 "$logs"/*.log >&2; [ "$1" != probe ] || curl --verbose --max-time 5 --output /dev/null "${@:2}" >&2; return 1; }
    sleep 0.2
  done
}

# PostgreSQL: that of Homebrew on macOS, that of the local services elsewhere.
if [ -n "$mac" ]; then
  PATH=$(brew --prefix postgresql@17)/bin:$PATH
  export PATH
  if [ ! -d "$PHONES_WORK/pg" ]; then
    initdb --pgdata "$PHONES_WORK/pg" --username provatia --auth trust --encoding UTF8 --locale C >"$logs/initdb.log"
    pg_ctl --pgdata "$PHONES_WORK/pg" --options "-p 5433 -c fsync=off -c max_connections=200" --log "$logs/postgres.log" start >/dev/null
  fi
fi
export PGPASSWORD=provatia
server=postgres://provatia:provatia@127.0.0.1:5433
wait_for 60 psql "$server/postgres" -c 'select 1' >/dev/null
for name in phones_kernel phones_platform; do
  psql "$server/postgres" --quiet -c "drop database if exists $name with (force)" -c "create database $name"
done

# The certificates.
if [ ! -s "$tls/cert.pem" ]; then
  # Extensions of a file of their own: OpenSSL 1.1.1 puts those of its own configuration beside -addext.
  printf '%s\n' '[req]' 'distinguished_name=name' 'x509_extensions=authority' 'prompt=no' '[name]' 'CN=Phones test authority' \
    '[authority]' 'basicConstraints=critical,CA:TRUE' 'keyUsage=critical,keyCertSign,cRLSign' 'subjectKeyIdentifier=hash' > "$tls/authority"
  openssl req -x509 -newkey rsa:2048 -nodes -days 365 -config "$tls/authority" -keyout "$tls/ca.key" -out "$tls/ca.pem" 2>/dev/null
  openssl req -newkey rsa:2048 -nodes -subj "/CN=exams.$domain" -keyout "$tls/key.pem" -out "$tls/request.pem" 2>/dev/null
  printf 'subjectAltName=DNS:kernel.%s,DNS:exams.%s\nextendedKeyUsage=serverAuth\nbasicConstraints=CA:FALSE\n' "$domain" "$domain" > "$tls/extensions"
  openssl x509 -req -in "$tls/request.pem" -CA "$tls/ca.pem" -CAkey "$tls/ca.key" -CAcreateserial -days 300 \
    -extfile "$tls/extensions" -out "$tls/cert.pem" 2>/dev/null
fi
if [ -n "$mac" ]; then
  address=127.0.0.1
  sudo security authorizationdb write com.apple.trust-settings.admin allow >/dev/null 2>&1 || true
  sudo security add-trusted-cert -d -r trustRoot -k /Library/Keychains/System.keychain "$tls/ca.pem" || echo "the Mac does not trust the authority" >&2
else
  # The host as the emulator reaches it, so that one name leads both there.
  address=10.0.2.2
  sudo ip address replace $address/32 dev lo
  sudo cp "$tls/ca.pem" /usr/local/share/ca-certificates/phones.crt
  sudo update-ca-certificates >/dev/null
  sudo sysctl --quiet net.ipv4.ip_unprivileged_port_start=80
fi
grep -q "exams.$domain" /etc/hosts || echo "$address exams.$domain kernel.$domain" | sudo tee -a /etc/hosts >/dev/null

# nginx, with what matters of installation/proxy/nginx.conf.
version=$(nginx -v 2>&1 | sed -E 's/.*nginx\/([0-9]+)\.([0-9]+).*/\1 \2/')
read -r major minor <<<"$version"
if ((major > 1 || minor >= 25)); then listen='listen 9443 ssl;' http2='http2 on;'; else listen='listen 9443 ssl http2;' http2=''; fi
cat > "$PHONES_WORK/nginx.conf" <<NGINX
worker_processes 2;
error_log $logs/nginx.log warn;
pid $PHONES_WORK/nginx.pid;
events { worker_connections 1024; }
http {
  log_format phones '\$time_iso8601 \$request_time \$status \$request_method \$host\$uri';
  access_log $logs/requests.log phones;
  client_body_temp_path $PHONES_WORK/body; proxy_temp_path $PHONES_WORK/proxy;
  fastcgi_temp_path $PHONES_WORK/fastcgi; uwsgi_temp_path $PHONES_WORK/uwsgi; scgi_temp_path $PHONES_WORK/scgi;
  server_tokens off;
  client_max_body_size 128m;
  proxy_read_timeout 10m;
  proxy_http_version 1.1;
  proxy_set_header Host \$http_host;
  proxy_set_header Connection "";
  ssl_certificate $tls/cert.pem;
  ssl_certificate_key $tls/key.pem;
  types { text/html html; text/javascript js; }
  $http2
  server { $listen server_name kernel.*; location / { proxy_pass http://127.0.0.1:18080; } }
  server {
    $listen
    server_name exams.*;
    location / { proxy_pass http://127.0.0.1:18082; }
    location /plain/ { root $PHONES_WORK; }
  }
}
NGINX
mkdir -p "$PHONES_WORK/plain"
cp phones/plain/* "$PHONES_WORK/plain/" 2>/dev/null || true
nginx -c "$PHONES_WORK/nginx.conf" -p "$PHONES_WORK/" 2>"$logs/nginx-start.log" || { cat "$logs/nginx-start.log" >&2; exit 1; }
# The line, begun again should it end, as it did on two machines of five.
addresses=127.0.0.1
[ -n "$mac" ] || addresses="127.0.0.1 10.0.2.2"
NODE=$(command -v node) ADDRESSES=$addresses nohup bash -c 'until sudo "$NODE" phones/line.mjs $ADDRESSES; do echo "the line ended with $?"; (sudo ss -ltnp || sudo lsof -nP -iTCP -sTCP:LISTEN) 2>/dev/null | grep -E ":443|:9999"; sleep 1; done' >"$logs/line.log" 2>&1 &
disown
wait_for 30 curl --silent --fail --max-time 3 --output /dev/null http://127.0.0.1:9999/

# The services.
export PROVATIA_DATABASE_URL=$server/phones_kernel PROVATIA_OBJECT_STORE_URL=file://$PHONES_WORK/objects PROVATIA_LISTEN_ADDRESS=127.0.0.1:18080
export PROVATIA_PLATFORM_DATABASE_URL=$server/phones_platform PROVATIA_PLATFORM_SECRET_KEY=AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8=
export PROVATIA_PLATFORM_LISTEN_ADDRESS=127.0.0.1:18082 PROVATIA_PLATFORM_KERNEL_URL=https://kernel.$domain PROVATIA_PLATFORM_PUBLIC_URL=https://exams.$domain/
export PROVATIA_PLATFORM_STAFF_INTERFACE_DIRECTORY=$PWD/packages/staff-interface/dist
export PROVATIA_PLATFORM_CANDIDATE_INTERFACE_DIRECTORY=$PWD/packages/candidate-interface/dist
export PROVATIA_PLATFORM_FONT_DIRECTORY=$PWD/crates/provatia-platform/fonts/fetched
target/debug/provatia-kernel migrate >"$logs/migrate.log"
target/debug/provatia-platform migrate >>"$logs/migrate.log"
tenant=$(target/debug/provatia-kernel tenant create --name "SMA Contoh")
scopes=()
for scope in content:read content:write deliveries:read deliveries:write attempts:read attempts:write events:read results:read results:score; do
  scopes+=("--scope=$scope")
done
credential=$(target/debug/provatia-kernel credential issue --tenant "$tenant" "${scopes[@]}")
nohup target/debug/provatia-kernel serve >"$logs/kernel.log" 2>&1 &
disown
probe() { curl --silent --fail --max-time 5 --output /dev/null "$@"; }
wait_for 60 probe http://127.0.0.1:18080/health/ready
wait_for 30 probe --cacert "$tls/ca.pem" "https://kernel.$domain/health/ready"
organization=$(target/debug/provatia-platform organization create --name "SMA Contoh" <<<"$credential")
invitation=$(target/debug/provatia-platform staff create-administrator --organization "$organization" \
  --email-address "administrator@example.org" --display-name "Administrator")
nohup target/debug/provatia-platform serve >"$logs/platform.log" 2>&1 &
disown
wait_for 60 probe http://127.0.0.1:18082/health/ready
wait_for 30 probe --cacert "$tls/ca.pem" "https://exams.$domain/candidate/"
node -e '
  const [file, kernel, platform, credential, organization, invitation] = process.argv.slice(1);
  require("node:fs").writeFileSync(file, JSON.stringify({ kernel, platform, credential, organization, invitation, administrator: "administrator@example.org" }));
' "$PHONES_WORK/installation.json" "https://kernel.$domain/" "https://exams.$domain/" "$credential" "$organization" "$invitation"
echo "the installation stands after $SECONDS s"
