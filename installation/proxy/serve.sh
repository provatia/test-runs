#!/bin/sh
# Starts nginx, and has it take up a certificate within seconds after its
# files changed, whoever changed them. nginx keeps the earlier one, and says
# why once, while a file is not whole or the key is another's.
set -eu
cd /etc/provatia/certificates

taken_up=$(cksum fullchain.pem privkey.pem)
while sleep 5; do
  held=$(cksum fullchain.pem privkey.pem) || continue
  [ "$held" != "$taken_up" ] || continue
  taken_up=$held
  nginx -s reload || true
done &
exec nginx -g 'daemon off;'
