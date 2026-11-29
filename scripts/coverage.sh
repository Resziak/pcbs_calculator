#!/bin/sh
# Test coverage with the floor CI enforces. Extra arguments go to cargo llvm-cov.
set -e
root=$(cd "$(dirname "$0")/.." && pwd)
exec docker run --rm -v "$root":/work:ro -w /work \
  -v pcbs-cov-target:/target -v pcbs-cov-cargo:/usr/local/cargo/registry -v pcbs-cov-bin:/tools \
  -e CARGO_TARGET_DIR=/target -e CARGO_BUILD_JOBS=4 rust:1.100-alpine sh -ec '
    apk add -q --no-cache musl-dev
    rustup component add llvm-tools-preview >/dev/null 2>&1
    export PATH="/tools/bin:$PATH"
    command -v cargo-llvm-cov >/dev/null || cargo install -q --locked cargo-llvm-cov --root /tools
    cargo coverage "$@"' sh "$@"
