# The secrets of the shell scripts that start an installation, which source
# this file: its passwords, credentials, and keys, new on each run.
# shellcheck shell=bash

# Prints 32 bytes of /dev/urandom as 64 hexadecimal digits.
secret() {
  od -An -N32 -tx1 /dev/urandom | tr -d ' \n'
}

# Prints 32 random bytes in base64, as a key the LTI tool or the assessment
# platform seals its secrets with.
sealing_key() {
  node --eval 'process.stdout.write(crypto.randomBytes(32).toString("base64"))'
}
