# The `tailor` CLI in a small image: docker run --rm -v "$PWD:/data" llm-context-fit /data/session.json -b 4000
FROM rust:1.97-slim-bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock rustfmt.toml ./
COPY crates crates
COPY bindings/python/Cargo.toml bindings/python/Cargo.toml
COPY bindings/node/Cargo.toml bindings/node/Cargo.toml
COPY bindings/wasm/Cargo.toml bindings/wasm/Cargo.toml
# The binding crates are workspace members; stub their sources so the CLI builds alone.
RUN mkdir -p bindings/python/src bindings/node/src bindings/wasm/src \
    && touch bindings/python/src/lib.rs bindings/node/src/lib.rs bindings/wasm/src/lib.rs \
    && printf 'fn main() {}\n' > bindings/node/build.rs \
    && cargo build --release --locked -p tailor-cli

FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=build /src/target/release/tailor /usr/local/bin/tailor
COPY examples/agent-session.json /examples/agent-session.json
ENTRYPOINT ["/usr/local/bin/tailor"]
CMD ["/examples/agent-session.json", "--budget", "12000"]
