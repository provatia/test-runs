# Serves the kernel and the assessment platform on a machine of macOS, after
# prepare.sh: over HTTPS, at names of the run, with a certificate authority of
# the run that the system trusts. Sets exams, kernel, and staff. What
# proxy_environment holds is told to the proxy.
# shellcheck shell=bash
say the authority, the names, and the services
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
sudo security authorizationdb write com.apple.trust-settings.admin allow
sudo security add-trusted-cert -d -r trustRoot -k /Library/Keychains/System.keychain "$work/authority.crt" && echo "the system trusts it"
echo '127.0.0.1 exams.provatia.test kernel.provatia.test' | sudo tee -a /etc/hosts
export NODE_EXTRA_CA_CERTS=$work/authority.crt SSL_CERT_FILE=$work/authority.crt CURL_CA_BUNDLE=$work/authority.crt
export STATE=$work/state.json
mkdir -p "$work/objects" "$work/pages" "$work/settings" "$work/link"
ln -s "$root/packages/staff-interface/dist" "$work/pages/staff"
ln -s "$root/packages/candidate-interface/dist" "$work/pages/candidate"
ln -s "$root/crates/provatia-platform/fonts/fetched" "$work/pages/fonts"
for database in provatia provatia_platform; do
  PGPASSWORD=provatia createdb --host=127.0.0.1 --port=5433 --username=provatia "$database"
done
proxy() {
  sudo env ${proxy_environment[@]+"${proxy_environment[@]}"} "$(command -v node)" places/proxy.mjs "$work/chain.pem" "$work/server.key" 443 exams.provatia.test=8082 kernel.provatia.test=8080 >> "$KEPT/logs/requests.log" 2>&1 &
}
proxy
PATH=$root/target/debug:$PATH DATABASE=postgres://provatia:provatia@127.0.0.1:5433 OBJECTS=file://$work/objects PAGES=$work/pages SETTINGS=$work/settings \
  bash places/services/serve.sh "$exams" "$kernel" "$work/link" > "$KEPT/logs/services.log" 2>&1 &
for _ in $(seq 120); do [ -e "$work/link/link" ] && break; sleep 1; done
[ -e "$work/link/link" ] || tail -20 "$KEPT/logs/services.log"
# Another piece of work on this machine starts its own.
end_services() {
  sudo pkill -f places/proxy.mjs
  pkill -f provatia-platform
  pkill -f provatia-kernel
  pg_ctl --pgdata="$data" --mode=fast --wait stop | tail -1
}
staff() { node places/provatia.mjs "$@"; }
staff enrol "$exams" "$(cat "$work/link/link")" rina@example.org
