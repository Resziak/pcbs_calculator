#!/bin/sh
# Checks that a running server answers. Usage: scripts/smoke.sh [base-url]
set -eu
base=${1:-http://127.0.0.1:3100}
fail() { echo "smoke: $1" >&2; exit 1; }
get() { curl -fsS --max-time 60 "$@"; }

deadline=$(($(date +%s) + 30))
until curl -fsS --max-time 5 -o /dev/null "$base/api/parts?table=cpu" 2>/dev/null; do
  [ "$(date +%s)" -lt "$deadline" ] || fail "no answer from $base after 30 s"
  sleep 1
done
get "$base/api/parts?table=cpu" | jq -e 'length > 0' >/dev/null || fail "the CPU list is empty"
get -H 'content-type: application/json' -d '{"budget":3000,"version":"pcbs2"}' "$base/api/build-maker" |
  jq -e '.builds | length == 5' >/dev/null || fail "build maker did not return 5 builds"
redirect=$(get -o /dev/null -w '%{http_code} %{redirect_url}' "$base/")
[ "$redirect" = "307 $base/calculator" ] || fail "/ answered: $redirect"
echo "smoke: ok"
