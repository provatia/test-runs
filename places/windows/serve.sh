# Serves Provatia on a Windows machine at the names of an installation, by
# sourcing this file after lib.sh: PostgreSQL of the machine, the kernel and
# the assessment platform in WSL from what the run $BUILD of places/build.sh
# kept, and a proxy that writes down each request. The authority that signs
# its certificate is made here, and trusted by this machine alone.
# shellcheck shell=bash
domain=provatia.test
exams=https://exams.$domain
kernel=https://kernel.$domain
places=$(cd "$here/.." && pwd)
export STATE=$work/state.json NODE_EXTRA_CA_CERTS=$work/authority.crt

# The path $1 as WSL sees it.
in_wsl() { cygpath -l -m "$1" | sed -E 's#^([A-Za-z]):#/mnt/\L\1#'; }
# A path of the API is no path of Git for Windows, which would make one of it.
staff() { MSYS2_ARG_CONV_EXCL='*' node "$(cygpath -m "$places/provatia.mjs")" "$@"; }

say PostgreSQL
powershell -NoProfile -Command 'Set-Service postgresql-x64-17 -StartupType Manual; Start-Service postgresql-x64-17'
# What an earlier piece of work on this machine left is made anew.
for database in provatia provatia_platform; do
  PGPASSWORD=root "/c/Program Files/PostgreSQL/17/bin/dropdb.exe" --if-exists --force --host=127.0.0.1 --username=postgres "$database"
  PGPASSWORD=root "/c/Program Files/PostgreSQL/17/bin/createdb.exe" --host=127.0.0.1 --username=postgres "$database"
done

say the certificate
(
  cd "$work" || exit
  export MSYS_NO_PATHCONV=1
  openssl req -x509 -newkey rsa:2048 -nodes -keyout authority.key -out authority.crt -days 2 -subj "/CN=Authority of the run" \
    -addext basicConstraints=critical,CA:TRUE -addext keyUsage=critical,keyCertSign,cRLSign
  openssl req -newkey rsa:2048 -nodes -keyout privkey.pem -out request.pem -subj "/CN=exams.$domain"
  printf 'subjectAltName=DNS:exams.%s,DNS:kernel.%s\nextendedKeyUsage=serverAuth\n' "$domain" "$domain" > names
  openssl x509 -req -in request.pem -CA authority.crt -CAkey authority.key -CAcreateserial -days 2 -out server.pem -extfile names
  cat server.pem authority.crt > fullchain.pem
) 2>&1 | grep -v '^[.+*-]*$'
certutil.exe -addstore -f Root "$(cygpath -w "$work/authority.crt")" | tail -2
printf '\r\n127.0.0.1 exams.%s kernel.%s\r\n' "$domain" "$domain" >> /c/Windows/System32/drivers/etc/hosts

say Provatia
gh run download "$BUILD" --repo "$GITHUB_REPOSITORY" --name kept-1 --dir "$work/build"
wsl.exe --unregister provatia > /dev/null 2>&1
wsl.exe --import provatia "$(cygpath -w "$work/provatia")" "$(cygpath -w "$work/build/root.tar.gz")" --version 1 2>&1 | tr -d '\0\r'
rm -rf "$work/build"
mkdir -p "$work/settings" "$work/told"
# Without it, the network of the candidate is gone.
start_proxy() {
  node "$(cygpath -m "$places/proxy.mjs")" "$(cygpath -m "$work/fullchain.pem")" "$(cygpath -m "$work/privkey.pem")" 443 \
    "exams.$domain=8082" "kernel.$domain=8080" >> "$KEPT/logs/requests.log" 2>&1 &
  proxy=$!
}
start_proxy
# Git for Windows checks the scripts out with the ends of lines of Windows.
tr -d '\r' < "$places/services/serve.sh" > "$work/serve.sh"
MSYS_NO_PATHCONV=1 wsl.exe -d provatia -- /usr/bin/env "SSL_CERT_FILE=$(in_wsl "$work/authority.crt")" "SETTINGS=$(in_wsl "$work/settings")" \
  /bin/bash "$(in_wsl "$work/serve.sh")" "$exams/" "$kernel" "$(in_wsl "$work/told")" > "$KEPT/logs/services.log" 2>&1 &
for _ in $(seq 60); do [ -e "$work/told/link" ] && break; sleep 1; done
taskkill //F //IM wslsettings.exe > /dev/null 2>&1
[ -e "$work/told/link" ] || { echo "the services did not come up"; tail -40 "$KEPT/logs/services.log"; exit 1; }
staff enrol "$exams/" "$(cat "$work/told/link")" rina@example.org
node "$(cygpath -m "$places/package.mjs")" "$(cygpath -m "$work/places.zip")" 7200
staff import "$(cygpath -m "$work/places.zip")"
