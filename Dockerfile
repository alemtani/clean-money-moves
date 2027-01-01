# The production image (DECISIONS.md, track D): the axum server, serving the built web app from
# the API's origin. A plain build holds no scenarios: a local run mounts the fixture at
# SCENARIOS_DIR. The deploy fills it from the private admin repository's checkout, passed as the
# `scenarios` build context (.github/workflows/deploy.yml), which takes the place of the empty
# stage below.

# The Rust toolchain pinned in rust-toolchain.toml (checked below).
ARG RUST_VERSION=1.97.0

FROM rust:${RUST_VERSION}-slim-trixie AS server
ARG RUST_VERSION
# The toolchain file also names dev-only components (clippy, rustfmt, llvm-tools); use the
# image's toolchain, after checking it is the pinned one.
ENV RUSTUP_TOOLCHAIN=${RUST_VERSION}
WORKDIR /src
COPY . .
RUN grep -qx "channel = \"${RUST_VERSION}\"" rust-toolchain.toml \
    || { echo "RUST_VERSION ${RUST_VERSION} doesn't match rust-toolchain.toml" >&2; exit 1; }
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p server && cp target/release/server /server

FROM scratch AS scenarios

FROM node:22-slim AS web
WORKDIR /web
COPY web/package.json web/package-lock.json ./
RUN npm ci
COPY web/ ./
# The Google app players sign in with: a public ID, built into the page. Without one there's no
# sign-in button.
ARG GOOGLE_CLIENT_ID=
ENV VITE_GOOGLE_CLIENT_ID=${GOOGLE_CLIENT_ID}
RUN npm run build

FROM debian:trixie-slim
# The slim image has no CA certificates, and the server's HTTPS client (Google sign-in's) won't start
# without them. The Rust image has them.
COPY --from=server /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/
COPY --from=server /server /usr/local/bin/server
COPY --from=web /web/dist /app/web
COPY --from=scenarios / /app/scenarios/
# The database lives on the host's volume, mounted at /data. The server runs as root because a
# fresh Fly volume is owned by root.
RUN mkdir -p /data
ENV WEB_DIR=/app/web \
    SCENARIOS_DIR=/app/scenarios \
    DATABASE_PATH=/data/game.sqlite \
    PORT=8080
EXPOSE 8080
CMD ["server"]
