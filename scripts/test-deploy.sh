#!/bin/sh
# Runs deploy.sh against stand-ins for gh and docker.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$tmp/app/scripts" "$tmp/bin" "$tmp/config/pcbs-deploy"
cp "$root/scripts/deploy.sh" "$tmp/app/scripts/"
echo token >"$tmp/config/pcbs-deploy/token"

cat >"$tmp/bin/gh" <<'EOF'
#!/bin/sh
case "$*" in
  *commits/main*) echo abc123 ;;
  *statuses*) echo "$*" >>"$LOG" ;;
  *deployments*) cat >>"$LOG"; echo >>"$LOG"; echo 7 ;;
esac
EOF
cat >"$tmp/bin/docker" <<'EOF'
#!/bin/sh
[ "$1" != "$FAIL" ]
EOF
printf '#!/bin/sh\nexit 0\n' >"$tmp/app/scripts/smoke.sh"
chmod +x "$tmp/bin/"* "$tmp/app/scripts/"*

export PATH="$tmp/bin:$PATH" XDG_CONFIG_HOME="$tmp/config" XDG_STATE_HOME="$tmp/state" LOG="$tmp/log" FAIL=none
run() { "$tmp/app/scripts/deploy.sh" >/dev/null; }
fail() { echo "test-deploy: $1" >&2; exit 1; }
reset() { rm -rf "$tmp/state" "$LOG"; touch "$LOG"; }

reset; FAIL=pull; run || fail "an unpublished image is not an error"
[ ! -s "$LOG" ] || fail "recorded a deployment without an image"

reset; FAIL=none; run || fail "deploy failed"
grep -q '"ref":"abc123"' "$LOG" || fail "no deployment for the commit"
grep -q 'deployments/7/statuses.*state=success' "$LOG" || fail "success not reported"
: >"$LOG"; run; [ ! -s "$LOG" ] || fail "deployed the same commit twice"

reset; FAIL=compose; if run; then fail "a failed start exited 0"; fi
grep -q 'state=failure' "$LOG" || fail "failure not reported"
: >"$LOG"; run; [ ! -s "$LOG" ] || fail "retried a broken commit"
echo "test-deploy: ok"
