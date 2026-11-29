#!/bin/sh
# Deploys the newest published image of main and records it under Deployments on GitHub.
# Run from cron; setup is in the README.
set -eu
cd "$(dirname "$0")/.."
repo=Resziak/pcbs_calculator
image=ghcr.io/resziak/pcbs_calculator
state=${XDG_STATE_HOME:-$HOME/.local/state}/pcbs-deploy
mkdir -p "$(dirname "$state")"

# One run at a time: a slow one must not overlap the next.
exec 9>"$state.lock"
flock -n 9 || exit 0

GH_TOKEN=$(cat "${XDG_CONFIG_HOME:-$HOME/.config}/pcbs-deploy/token")
export GH_TOKEN

sha=$(gh api "repos/$repo/commits/main" --jq .sha)
[ "$sha" != "$(cat "$state" 2>/dev/null)" ] || exit 0
# Fails until CI has published this commit; the next run tries again.
docker pull -q "$image:$sha" || exit 0

id=$(printf '{"ref":"%s","environment":"production","auto_merge":false,"required_contexts":[]}' "$sha" |
  gh api "repos/$repo/deployments" --input - --jq .id)

# shortcut: no rollback and the compose file is the local checkout's; add them if a bad deploy or a compose change bites.
result=failure
if docker tag "$image:$sha" pcbs-calculator:local && docker compose up -d --no-build && scripts/smoke.sh; then
  result=success
fi
gh api "repos/$repo/deployments/$id/statuses" -f state=$result --silent
# Saved after a failure too, so a broken commit is tried once. Delete the file to retry.
echo "$sha" >"$state"
echo "deploy: $sha $result"
[ $result = success ]
