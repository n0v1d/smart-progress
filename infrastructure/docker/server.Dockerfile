# Build from the repository root (docker-compose.yml does this).
# Works with both the classic Docker builder and BuildKit.

FROM rust:1.100.1-slim-trixie AS build
WORKDIR /src
# The image already has the pinned compiler; this stops rustup fetching extras.
ENV RUSTUP_TOOLCHAIN=1.100.1

# 1. Compile the dependencies from the manifests alone, so this slow layer is
#    reused until a dependency changes. The desktop app is a workspace member,
#    so Cargo needs its manifest too, but nothing from it is compiled.
COPY Cargo.toml Cargo.lock ./
COPY apps/server/Cargo.toml apps/server/
COPY apps/client/src-tauri/Cargo.toml apps/client/src-tauri/
COPY crates/domain/Cargo.toml crates/domain/
RUN mkdir -p apps/server/src apps/client/src-tauri/src crates/domain/src \
    && touch apps/server/src/lib.rs apps/client/src-tauri/src/lib.rs crates/domain/src/lib.rs \
    && echo 'fn main() {}' > apps/server/src/main.rs \
    && cargo build --release --locked -p momentum-server

# 2. Compile the real code. `touch` makes Cargo notice that the stubs changed.
COPY crates crates
COPY apps/server apps/server
RUN touch apps/server/src/lib.rs apps/server/src/main.rs crates/domain/src/lib.rs \
    && cargo build --release --locked -p momentum-server
# The runtime image has no shell, so the uploads folder is made here.
RUN mkdir /uploads

FROM gcr.io/distroless/cc-debian13:nonroot
COPY --from=build /src/target/release/momentum-server /usr/local/bin/momentum-server
# A new volume mounted here inherits this ownership, so the server can write.
COPY --from=build --chown=nonroot:nonroot /uploads /data/uploads
ENV UPLOAD_DIR=/data/uploads
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=5s --start-period=20s --retries=3 \
    CMD ["/usr/local/bin/momentum-server", "healthcheck"]
ENTRYPOINT ["/usr/local/bin/momentum-server"]
CMD ["serve"]
