#!/bin/sh
# Starts nginx, and has it take up a certificate within a minute after its
# files changed, whoever changed them. nginx keeps the earlier one, and says
# why, while a file is not whole or the key is another's.
set -eu
cd /etc/provatia/certificates

taken_up=$(cksum fullchain.pem privkey.pem)
while sleep 60; do
  held=$(cksum fullchain.pem privkey.pem) || continue
  [ "$held" = "$taken_up" ] || ! nginx -s reload || taken_up=$held
done &
exec nginx -g 'daemon off;'
