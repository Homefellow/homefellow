# syntax=docker/dockerfile:1
# The Homefellow home hub (docs/home-node.md, "Docker"). Build from the repository's root:
#
#   docker build -f services/node/Dockerfile -t homefellow-node .
#   docker buildx build --platform linux/amd64,linux/arm64 -f services/node/Dockerfile -t homefellow-node .
#
# The build stage uses the toolchain rust-toolchain.toml pins; the image that runs is Debian slim with the one
# binary, running as an unprivileged user, its data in the /data volume and its master key as a Docker secret.

FROM rust:1.99.0-bookworm AS build
WORKDIR /src
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --locked --release -p homefellow-node \
    && install -m 0755 target/release/homefellow-node /usr/local/bin/homefellow-node

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --user-group --home-dir /data --shell /usr/sbin/nologin homefellow \
    && install -d -m 0700 -o homefellow -g homefellow /data
COPY --from=build /usr/local/bin/homefellow-node /usr/local/bin/homefellow-node
USER homefellow
ENV HOMEFELLOW_NODE_CONFIG=/data/node.toml \
    HOMEFELLOW_NODE_MASTER_KEY_FILE=/run/secrets/homefellow_master_key
VOLUME ["/data"]
# 7420: the console. 7421: the mailbox, when [mailbox] enabled = true. 7422: the hub's API, when [api] enabled =
# true. 7423/udp: the tunnel's direct path, when [tunnel] enabled = true with bind = "0.0.0.0:7423" (it works
# through the relay without it).
EXPOSE 7420 7421 7422 7423/udp
# Only reads the health the running hub writes; never opens the household itself.
HEALTHCHECK --interval=60s --timeout=10s --start-period=30s CMD ["homefellow-node", "status", "--if-running"]
STOPSIGNAL SIGTERM
ENTRYPOINT ["homefellow-node"]
CMD ["run"]
