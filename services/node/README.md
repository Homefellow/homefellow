# The home hub's packaging (`services/node/`)

How to run `homefellow-node` (`crates/node/`) as a service. The guide is [docs/home-node.md](../../docs/home-node.md).

| File | |
|---|---|
| `Dockerfile` (+ `Dockerfile.dockerignore`) | Multi-stage build from the repository's root; runs as an unprivileged user with `/data` as a volume. |
| `docker-compose.yml` | The image with its master key as a Docker secret, a read-only root, no capabilities, the console on `127.0.0.1:7420`. |
| `homefellow-node.service` | Hardened systemd unit: `DynamicUser=yes`, `LoadCredential=master_key:…`, `ProtectSystem=strict`, `PrivateTmp=yes`. |
| `org.homefellow.node.plist` | macOS LaunchAgent template. |
| `home-assistant-addon/` | A local Home Assistant add-on around a binary built for the machine. |
| `home-assistant/` | A Home Assistant package for the hub's REST API and webhooks: today's agenda and open to-dos as sensors, adding to Groceries by voice, and a webhook automation. |
| `install.sh` | POSIX installer and upgrader for packages from a chosen release base. Verifies SHA-256, keeps `homefellow-node.prev` and supports `--rollback`. |
| `package.sh` | Builds and packages `homefellow-node-<version>-<os>-<arch>.tar.gz`, `SHA256SUMS.txt`, `latest`, and `install.sh` into `services/node/out/release/`. |
| `install-test.sh` | Offline smoke test verifying fresh install, upgrade, SHA-256 tamper refusal, and `--rollback`. |

Check the unit with `systemd-analyze verify services/node/homefellow-node.service` (with the binary installed), and test the installer offline with `services/node/install-test.sh`.
