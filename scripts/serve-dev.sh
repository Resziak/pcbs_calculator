#!/bin/sh
# Development server on 127.0.0.1:3100: rebuilds the interface and reloads the page on save.
# The API server runs behind it on the next port; restart this script after editing the server or data.
# Another port: PORT=3200 scripts/serve-dev.sh
set -e
cd "$(dirname "$0")/.."
port=${PORT:-3100}
api=$((port + 1))
stop() { docker rm -f pcbs-dev-api pcbs-dev-web >/dev/null 2>&1 || true; }
stop
trap stop EXIT
trap 'exit 130' INT TERM
scripts/cargo.sh cargo build -p server -p seed
scripts/cargo.sh target/debug/seed target/parts.db >/dev/null
CARGO_DOCKER_ARGS="-d --network host --name pcbs-dev-api -e SQLITE_PATH=/work/target/parts.db -e PORT=$api -e FEEDBACK_PATH=/work/target/feedback.jsonl" scripts/cargo.sh target/debug/server >/dev/null
CARGO_DOCKER_ARGS="--init --network host --name pcbs-dev-web" scripts/cargo.sh trunk serve --config crates/web/Trunk.toml \
  --address 127.0.0.1 --port "$port" --proxy-backend "http://127.0.0.1:$api/api/" --watch /work/crates/web --watch /work/crates/core
