# Build on the host architecture, including Apple Silicon, for Debian amd64.
FROM --platform=$BUILDPLATFORM rust:1.97-slim-bookworm AS build
ARG BUILDARCH
RUN if [ "$BUILDARCH" != amd64 ]; then \
      apt-get update && apt-get install -y --no-install-recommends gcc-x86-64-linux-gnu libc6-dev-amd64-cross && \
      rustup target add x86_64-unknown-linux-gnu; \
    fi
ENV CC_x86_64_unknown_linux_gnu=x86_64-linux-gnu-gcc \
    CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=x86_64-linux-gnu-gcc
WORKDIR /build
COPY packages packages
# Git archives keep the commit timestamp. A branch switch can otherwise make
# changed local crates look older than a cached Cargo build.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/build/packages/server-rust/target,sharing=locked \
    find packages -type f -exec touch {} + && \
    cargo build --locked --release --manifest-path packages/server-rust/Cargo.toml \
      --target x86_64-unknown-linux-gnu -j 3 && \
    cp packages/server-rust/target/x86_64-unknown-linux-gnu/release/podlist-server /podlist-server

FROM scratch
COPY --from=build /podlist-server /bin/podlist-server
