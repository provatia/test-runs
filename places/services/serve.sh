#!/bin/bash
# Prepares the databases of a run and serves the kernel and the assessment
# platform on the loopback interface, from the programs and pages at the
# places of the release images, in WSL on Windows or on macOS.
# serve.sh <the platform's public URL> <the kernel's> <directory of the invitation link>
set -euo pipefail
exams=$1 kernel=$2 told=$3
database=${DATABASE:-postgres://postgres:root@127.0.0.1:5432}
export PROVATIA_DATABASE_URL=$database/provatia PROVATIA_OBJECT_STORE_URL=${OBJECTS:-file:///objects} PROVATIA_LISTEN_ADDRESS=127.0.0.1:8080
export PROVATIA_PLATFORM_DATABASE_URL=$database/provatia_platform PROVATIA_PLATFORM_KERNEL_URL=$kernel PROVATIA_PLATFORM_PUBLIC_URL=$exams
export PROVATIA_PLATFORM_SECRET_KEY=AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8= PROVATIA_PLATFORM_LISTEN_ADDRESS=127.0.0.1:8082
export PROVATIA_PLATFORM_STAFF_INTERFACE_DIRECTORY=${PAGES:-/usr/share/provatia-platform}/staff
export PROVATIA_PLATFORM_CANDIDATE_INTERFACE_DIRECTORY=${PAGES:-/usr/share/provatia-platform}/candidate
export PROVATIA_PLATFORM_FONT_DIRECTORY=${PAGES:-/usr/share/provatia-platform}/fonts
export PROVATIA_PLACES_SETTINGS=${SETTINGS:-/settings}
provatia-kernel migrate
tenant=$(provatia-kernel tenant create --name "Example School")
credential=$(provatia-kernel credential issue --tenant "$tenant" \
  --scope=content:read --scope=content:write --scope=deliveries:read --scope=deliveries:write --scope=attempts:read \
  --scope=attempts:write --scope=events:read --scope=results:read --scope=results:score)
provatia-kernel serve &
provatia-platform migrate
until curl --silent --fail --output /dev/null "$kernel/health/ready"; do sleep 0.3; done
organization=$(provatia-platform organization create --name "Example School" <<<"$credential")
provatia-platform staff create-administrator --organization "$organization" --email-address rina@example.org \
  --display-name "Rina Halim" > "$told/link.next"
provatia-platform serve &
until curl --silent --fail --output /dev/null http://127.0.0.1:8082/health/ready; do sleep 0.3; done
mv "$told/link.next" "$told/link"
wait
