#!/bin/sh
# Has Let's Encrypt issue the certificate of the installation, and renew it:
# certbot, asked again every 12 hours, keeps the one there is until two thirds
# of its time have passed, or it lacks a name. Let's Encrypt fetches a proof
# at port 80 of each name, which leads to this container.
#
# Given `once`, it ends with the answer. The settings of another authority are
# certbot's own, in the file cli.ini of the certificate's directory.
set -eu
cd /etc/letsencrypt

names=kernel.$PROVATIA_DOMAIN,exams.$PROVATIA_DOMAIN
case ,$COMPOSE_PROFILES, in
*,lti-tool,*) names=$names,lti.$PROVATIA_DOMAIN ;;
esac

# The proxy reads the two files under these names, whoever wrote them. Certbot
# refuses to run twice at once, so each waits its turn, or with the option
# --nonblock gives up.
obtain() {
  flock "$@" /var/lib/letsencrypt/turn \
    certbot certonly --standalone --http-01-port 8080 --cert-name provatia --domains "$names" \
    --renew-with-new-domains --keep-until-expiring --non-interactive --agree-tos \
    --register-unsafely-without-email &&
    ln -sf live/provatia/fullchain.pem live/provatia/privkey.pem .
}

# A directory that was copied by a program which follows links, as scp does,
# is none of certbot's to renew: each time it would obtain another certificate,
# beside the one that is served.
[ -L live/provatia/fullchain.pem ] || rm -rf archive live renewal

if [ "${1:-}" = once ]; then
  obtain
  exit
fi
# A proxy that asked for this container's address while it was away asks again
# after 3 seconds, and answers the authority with 502 until then.
sleep 5
obtain --nonblock || echo "The certificate was not renewed. The next attempt is in 12 hours."
sleep 43200
# Read anew, since an upgrade may have changed it.
exec "$0"
