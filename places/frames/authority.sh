# An authority of the run and a certificate of it for both sites, in the
# directory $1. Sourced.
# shellcheck shell=bash
(
  cd "$1" || exit
  openssl req -x509 -newkey rsa:2048 -nodes -keyout authority.key -out authority.crt -days 2 -subj "/CN=Authority of the frames" \
    -addext basicConstraints=critical,CA:TRUE -addext keyUsage=critical,keyCertSign,cRLSign
  openssl req -newkey rsa:2048 -nodes -keyout server.key -out server.request -subj "/CN=lti.provatia.test"
  printf 'subjectAltName=DNS:moodle.campus.test,DNS:lti.provatia.test\nextendedKeyUsage=serverAuth\n' > server.names
  openssl x509 -req -in server.request -CA authority.crt -CAkey authority.key -CAcreateserial -days 2 -out server.crt -extfile server.names
  cat server.crt authority.crt > chain.pem
) 2>&1 | grep -v '^[.+*-]*$'
