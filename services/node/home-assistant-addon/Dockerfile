# The Homefellow home hub as a Home Assistant add-on (docs/home-node.md, "Home Assistant").
#
# Home Assistant builds this folder on its own machine, so the binary goes in first. Build it for the add-on's
# architecture from the repository's root and copy it here as `homefellow-node` (for a Raspberry Pi 4 or 5):
#
#   cargo build --locked --release -p homefellow-node --target aarch64-unknown-linux-gnu
#   cp target/aarch64-unknown-linux-gnu/release/homefellow-node services/node/home-assistant-addon/
#
# then copy this folder into Home Assistant's /addons and install it from the add-on store's Local add-ons.
#
# The hub runs as its own unprivileged user (`homefellow`, uid and gid 10001): run.sh starts
# as root only to make the master key and node.toml the first time and hand the hub's folders to that user, then
# drops to it with setpriv (util-linux, in every Debian image) with no capabilities.
ARG BUILD_FROM=debian:bookworm-slim
FROM ${BUILD_FROM}
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates jq \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --system --gid 10001 homefellow \
    && useradd --system --uid 10001 --gid homefellow --home-dir /data/hub --no-create-home \
        --shell /usr/sbin/nologin homefellow \
    && command -v setpriv
COPY homefellow-node /usr/local/bin/homefellow-node
COPY run.sh /run.sh
RUN chmod 0755 /usr/local/bin/homefellow-node /run.sh
STOPSIGNAL SIGTERM
CMD ["/run.sh"]
