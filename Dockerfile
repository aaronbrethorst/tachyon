# syntax=docker/dockerfile:1

# Build a static binary against musl, so the final image needs nothing beside it.
FROM rust:1-alpine@sha256:1906bb6dd3d6de828a5b0707f06fb35c1f1de4e79c3bceb0193df54e7caa6d32 AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked \
    && cp target/release/tachyon /tachyon

FROM scratch
COPY --from=build /tachyon /tachyon
USER 65534:65534
EXPOSE 8789
VOLUME ["/data"]
HEALTHCHECK --interval=30s --timeout=3s --start-period=10s --retries=3 \
    CMD ["/tachyon", "healthcheck"]
ENTRYPOINT ["/tachyon"]
CMD ["serve", "--data", "/data", "--listen", "0.0.0.0:8789"]
