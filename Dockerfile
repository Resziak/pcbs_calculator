# Toolchain; scripts/cargo.sh uses this stage on its own.
FROM rust:1.100-alpine AS toolchain
RUN apk add --no-cache musl-dev curl brotli libstdc++ libgcc \
 && rustup target add wasm32-unknown-unknown \
 && rustup component add clippy rustfmt \
 && curl -fsSL -o /tmp/trunk.tar.gz https://github.com/trunk-rs/trunk/releases/download/v0.22.2/trunk-x86_64-unknown-linux-musl.tar.gz \
 && curl -fsSL -o /usr/local/bin/tailwindcss https://github.com/tailwindlabs/tailwindcss/releases/download/v4.3.3/tailwindcss-linux-x64-musl \
 && printf '%s  %s\n' 4a90216d93c553f3d8b7401fce0dee588e0fb1eb1c6a379ebac81fabe820f25b /tmp/trunk.tar.gz a04d34ceacc8f52cbe8920ad846cdeb61d3d0021dba32db0d1f77c9d9fad7a6c /usr/local/bin/tailwindcss | sha256sum -c \
 && tar -xzf /tmp/trunk.tar.gz -C /usr/local/bin && rm /tmp/trunk.tar.gz \
 && chmod +x /usr/local/bin/tailwindcss
ENV CARGO_BUILD_JOBS=4 CARGO_INCREMENTAL=0

FROM toolchain AS build
WORKDIR /work
ENV TRUNK_SKIP_VERSION_CHECK=true
COPY Cargo.toml Cargo.lock ./
COPY crates/core/Cargo.toml crates/core/
COPY crates/seed/Cargo.toml crates/seed/
COPY crates/server/Cargo.toml crates/server/
COPY crates/web/Cargo.toml crates/web/
# Compiles the dependencies alone, against empty crates, so this layer changes only with the manifests.
RUN mkdir crates/core/src crates/seed/src crates/server/src crates/web/src \
 && touch crates/core/src/lib.rs crates/seed/src/lib.rs crates/server/src/lib.rs \
 && echo 'fn main() {}' | tee crates/seed/src/main.rs crates/server/src/main.rs crates/web/src/main.rs >/dev/null \
 && cargo build --release --locked -p server -p seed \
 && cargo build --release --locked -p web --target wasm32-unknown-unknown
COPY crates crates
# Cargo judges staleness by file time, so the sources are touched to make sure the empty crates
# built above are never reused.
RUN find crates -type f -exec touch {} + \
 && cargo build --release --locked -p server -p seed \
 && cp target/release/server target/release/seed . \
 && trunk build --release --config crates/web/Trunk.toml \
 && find dist -type f \( -name '*.wasm' -o -name '*.js' -o -name '*.css' -o -name '*.html' -o -name '*.svg' \) \
      -exec gzip -9 -k {} \; -exec brotli -k {} \;
# After the code, so that editing the part lists does not recompile anything.
COPY data data
RUN ./seed /work/parts.db

FROM scratch
# Links the published package to this repository.
LABEL org.opencontainers.image.source=https://github.com/Resziak/pcbs_calculator
WORKDIR /app
COPY --from=build /work/server ./server
COPY --from=build /work/dist ./web
COPY --from=build /work/parts.db ./data/parts.db
ENV SQLITE_PATH=/app/data/parts.db WEB_DIR=/app/web PORT=3000
USER 10001:10001
EXPOSE 3000
CMD ["/app/server"]
