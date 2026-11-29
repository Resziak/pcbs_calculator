#!/bin/sh
# Runs a command in the Rust toolchain image: scripts/cargo.sh cargo test
set -e
root=$(cd "$(dirname "$0")/.." && pwd)
image=pcbs-rust-dev
docker image inspect $image >/dev/null 2>&1 || docker build -q --target toolchain -t $image "$root" >&2
mkdir -p "$root/target/cargo-home"
exec docker run --rm -u "$(id -u):$(id -g)" ${CARGO_DOCKER_ARGS:-} \
  -e CARGO_HOME=/work/target/cargo-home -e HOME=/tmp -e XDG_CACHE_HOME=/work/target/cache -e TRUNK_SKIP_VERSION_CHECK=true -e TRUNK_OFFLINE=false -e CARGO_INCREMENTAL=1 \
  -v "$root":/work -w /work $image "$@"
