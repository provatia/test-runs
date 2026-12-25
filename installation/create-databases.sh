#!/usr/bin/env bash
# Creates the roles the kernel and the assessment platform connect as, none a
# superuser, each owning its database, which no other role may connect to.
# Each creates the roles its migrations create and grants them to itself,
# which CREATEROLE allows for the roles a role creates (PostgreSQL
# documentation, "Role Attributes"). installation.sh adds the LTI tool's.
set -euo pipefail
psql --variable=ON_ERROR_STOP=1 --username="$POSTGRES_USER" --dbname=postgres \
  --set=kernel_password="$PROVATIA_KERNEL_DATABASE_PASSWORD" \
  --set=platform_password="$PROVATIA_PLATFORM_DATABASE_PASSWORD" <<'SQL'
CREATE ROLE provatia LOGIN CREATEROLE PASSWORD :'kernel_password';
CREATE DATABASE provatia OWNER provatia;
REVOKE ALL ON DATABASE provatia FROM PUBLIC;
CREATE ROLE provatia_platform LOGIN CREATEROLE PASSWORD :'platform_password';
CREATE DATABASE provatia_platform OWNER provatia_platform;
REVOKE ALL ON DATABASE provatia_platform FROM PUBLIC;
SQL
