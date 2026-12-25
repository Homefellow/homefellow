#!/usr/bin/env bash
# The mailbox's tests against the Cloudflare Worker, all on this machine under `wrangler dev`: no account, no
# login, nothing deployed. Not part of scripts/test.sh, since it needs wrangler and takes a minute or two.
#
#   services/mailbox/check.sh
#
# 1. Builds the Worker as it would be deployed (no test hooks) and checks no test hook is in it.
# 2. Builds it with the test hooks, and starts two `wrangler dev`s from fresh, empty state: one over HTTP, one
#    over HTTPS with a certificate made here for the occasion. Runs every test marked as needing wrangler
#    against them: the conformance suite and the review's cases through the HTTP client, the Worker's own
#    cases, HTTPS, and two of the core's devices keeping in step.
# 3. Starts the test build once more on what main's build stored before the queue (fixtures/main-before-queue,
#    copied fresh, without the alarms it left set: a household made by
#    crates/mailbox/tests/fixtures/make_main_household.rs) and checks the household opens, is migrated, and
#    carries on (crates/mailbox/tests/migration.rs).
# 4. Starts the deploy build under `wrangler dev` with the deploy configuration (wrangler.toml), its
#    placeholders filled with local values and its rate windows shortened so a test can wait one out, and runs
#    the checks that need no test hooks (tests/deploy_build.rs).
# 5. Stops every `wrangler dev` by its process id (each with what it started) however it ends, and removes
#    their state. If a `wrangler dev` exits during the tests because its development proxy lost the runtime
#    (`Error inside ProxyWorker` in its log, which happens rarely under load and isn't part of a deployment),
#    that run is made once more from fresh state; any other exit, and any test failing, is a failure.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
export PATH="$HOME/.cargo/bin:$HOME/.bun/bin:$HOME/.local/bin:$PATH"
# Keep the test traffic out of Wrangler's separate local request store.
# The tests inspect Worker state directly. Preserve normal failure logs.
export CARGO_PROFILE_DEV_DEBUG=0 WRANGLER_SEND_METRICS=false X_LOCAL_OBSERVABILITY=false
# Nothing here may reach an account, whatever the shell had set.
unset CLOUDFLARE_API_TOKEN CLOUDFLARE_API_KEY CLOUDFLARE_EMAIL CLOUDFLARE_ACCOUNT_ID CF_API_TOKEN CF_ACCOUNT_ID || true

# shellcheck source=scripts/lib/worker-deploy.sh
source "$here/../../scripts/lib/worker-deploy.sh"
check_worker_tools
work=$(mktemp -d)
pids=()

# Each wrangler is started in a session of its own, so its process group id is its process id: stopping the
# group by that id also stops the workerd it started.
stop_all() {
    for pid in "${pids[@]}"; do
        kill -TERM -- "-$pid" 2>/dev/null || true
        for _ in $(seq 1 50); do
            kill -0 "$pid" 2>/dev/null || break
            sleep 0.1
        done
        kill -KILL -- "-$pid" 2>/dev/null || true
    done
    pids=()
}

stop() {
    local status=$?
    if [ "$status" -ne 0 ] && ls "$work"/*.log >/dev/null 2>&1; then
        # Kept for looking into a failure; target/ isn't in Git.
        mkdir -p "$here/target/check-logs"
        cp -r "$work"/*.log "$work"/debug-* "$here/target/check-logs/" 2>/dev/null || true
        echo "logs kept in services/mailbox/target/check-logs" >&2
    fi
    stop_all
    rm -rf "$work"
    exit "$status"
}
trap stop EXIT
trap 'exit 130' INT TERM HUP

free_port() {
    local p=$1
    while (exec 3<>"/dev/tcp/127.0.0.1/$p") 2>/dev/null; do
        p=$((p + 1))
    done
    echo "$p"
}

wait_for() {
    local url=$1 log=$2
    for _ in $(seq 1 120); do
        if curl -sk -o /dev/null -X POST "$url/v1/members"; then
            return 0
        fi
        sleep 0.5
    done
    echo "wrangler dev didn't come up at $url:" >&2
    cat "$log" >&2
    return 1
}

# Starts a `wrangler dev` in a session of its own, from empty state. Arguments: a name for its logs and state,
# the configuration, the port, then any more flags. Its own debug log goes to debug-<name>/.
start() {
    local name=$1 config=$2 port=$3
    shift 3
    rm -rf "$work/state-$name"
    mkdir -p "$work/debug-$name"
    WRANGLER_LOG_PATH="$work/debug-$name" setsid wrangler dev -c "$config" --ip 127.0.0.1 --port "$port" \
        --persist-to "$work/state-$name" --log-level warn --show-interactive-dev-session=false "$@" \
        >>"$work/$name.log" 2>&1 </dev/null &
    pids+=($!)
}

# Whether every wrangler dev started is still running.
all_running() {
    for pid in "${pids[@]}"; do
        kill -0 "$pid" 2>/dev/null || return 1
    done
}

# Whether a wrangler dev's development proxy lost its runtime: the one exit forgiven.
proxy_lost() {
    grep -rqs "Error inside ProxyWorker" "$work"/debug-*
}

# Runs `$@` (which starts its wrangler devs and runs its tests) and, if a wrangler dev exited because its proxy
# lost the runtime, once more from fresh state.
with_one_rerun() {
    local status=0
    "$@" || status=$?
    if [ "$status" -ne 0 ] && ! all_running && proxy_lost; then
        echo "== a wrangler dev's proxy lost its runtime (log follows); running again from fresh state" >&2
        grep -rhs -A3 "Error inside ProxyWorker" "$work"/debug-* | head -n 8 >&2
        stop_all
        rm -rf "$work"/debug-*
        status=0
        "$@" || status=$?
    fi
    if [ "$status" -eq 0 ] && ! all_running; then
        echo "a wrangler dev exited during the tests" >&2
        status=1
    fi
    stop_all
    return "$status"
}

cd "$here"

echo "== the Worker's own unit tests (the memory budget, sources), natively"
cargo test --lib --quiet

echo "== building the Worker as deployed (no test hooks)"
python3 -IB ../../scripts/build_paths.py worker >"$work/build.log" 2>&1 || { cat "$work/build.log" >&2; exit 1; }
# Nothing a test can set may be in it: the hooks' headers, the context the test build passes to its objects,
# the fields that carry a namespace or a write to fail, or the messages of a failure on purpose.
hooks="homefellow-test-|hf-context|fail_write|abandon_upload|sweep_age|reset_mem|rows_written|on purpose|namespace\"|\"test\""
if grep -aEq "$hooks" build/index_bg.wasm build/index.js; then
    echo "the deploy build holds a test hook:" >&2
    grep -aEo "$hooks" build/index_bg.wasm build/index.js | sort -u >&2
    exit 1
fi

echo "== building the Worker with the test hooks"
worker-build --release -d build-local . --features test-hooks >"$work/build-local.log" 2>&1 || { cat "$work/build-local.log" >&2; exit 1; }
# So the check above means something: the names are findable when they're compiled in.
for name in homefellow-test-now hf-context fail_write abandon_upload; do
    grep -aq "$name" build-local/index_bg.wasm || { echo "the test build lacks $name: the search can't be trusted" >&2; exit 1; }
done

echo "== a certificate authority and a certificate for 127.0.0.1, for HTTPS"
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -days 2 -subj "/CN=homefellow check.sh CA" \
    -addext "basicConstraints=critical,CA:TRUE" -addext "keyUsage=critical,keyCertSign" \
    -keyout "$work/ca.key" -out "$work/ca.pem" 2>/dev/null
openssl req -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -subj "/CN=localhost" \
    -keyout "$work/leaf.key" -out "$work/leaf.csr" 2>/dev/null
printf 'subjectAltName=DNS:localhost,IP:127.0.0.1\nbasicConstraints=critical,CA:FALSE\nextendedKeyUsage=serverAuth\nkeyUsage=critical,digitalSignature\n' >"$work/leaf.ext"
openssl x509 -req -in "$work/leaf.csr" -CA "$work/ca.pem" -CAkey "$work/ca.key" -CAcreateserial -days 2 \
    -extfile "$work/leaf.ext" -out "$work/leaf.pem" 2>/dev/null

http_port=$(free_port 8790)
https_port=$(free_port $((http_port + 1)))
deploy_port=$(free_port $((https_port + 1)))
legacy_port=$(free_port $((deploy_port + 1)))

# Four tests at a time: with sixteen, `wrangler dev`'s proxy lost its runtime in about half the runs.
test_build_run() {
    echo "== the test build: wrangler dev over HTTP on 127.0.0.1:$http_port, and over HTTPS on 127.0.0.1:$https_port"
    cd "$here"
    start http wrangler.local.toml "$http_port"
    wait_for "http://127.0.0.1:$http_port" "$work/http.log"
    start https wrangler.local.toml "$https_port" --local-protocol https --https-key-path "$work/leaf.key" --https-cert-path "$work/leaf.pem"
    wait_for "https://127.0.0.1:$https_port" "$work/https.log"
    cd "$root"
    HOMEFELLOW_WRANGLER_URL="http://127.0.0.1:$http_port" \
    HOMEFELLOW_WRANGLER_STATE="$work/state-http" \
    HOMEFELLOW_WRANGLER_HTTPS_URL="https://127.0.0.1:$https_port" \
    HOMEFELLOW_WRANGLER_CA="$work/ca.pem" \
        cargo test -p homefellow-mailbox -p homefellow-mailbox-client --no-fail-fast --quiet -- --ignored \
        --test-threads=4 --skip the_deploy_build --skip a_durable_object_from_main
}

legacy_run() {
    echo "== the test build on what main's build stored, on 127.0.0.1:$legacy_port"
    rm -rf "$work/state-legacy"
    mkdir -p "$work/state-legacy"
    cp -r "$here/fixtures/main-before-queue/v3" "$work/state-legacy/"
    # The alarms main's build left set (for 2026-11-24) are long past, so they'd go off the moment wrangler dev
    # starts, at the platform's real time, while the test's clock is the fixture's: the tidy would note when
    # bundles were stored, and when to tidy next, weeks ahead of the test's clock, and nothing would be dropped
    # when the test expects it. The copy is started with none; the alarms the requests set are hours ahead.
    python3 - "$work/state-legacy" <<'PY'
import pathlib, sqlite3, sys
for db in pathlib.Path(sys.argv[1]).glob("v3/do/*/*.sqlite"):
    if db.name == "metadata.sqlite":
        continue
    c = sqlite3.connect(db)
    if c.execute("SELECT 1 FROM sqlite_master WHERE name = '_cf_METADATA'").fetchone():
        c.execute("DELETE FROM _cf_METADATA WHERE key = 1")  # the object's alarm
        c.commit()
    c.close()
PY
    cd "$here"
    # Not through start(), which begins from empty state.
    mkdir -p "$work/debug-legacy"
    WRANGLER_LOG_PATH="$work/debug-legacy" setsid wrangler dev -c wrangler.local.toml --ip 127.0.0.1 --port "$legacy_port" \
        --persist-to "$work/state-legacy" --log-level warn --show-interactive-dev-session=false \
        >>"$work/legacy.log" 2>&1 </dev/null &
    pids+=($!)
    wait_for "http://127.0.0.1:$legacy_port" "$work/legacy.log"
    cd "$root"
    HOMEFELLOW_LEGACY_URL="http://127.0.0.1:$legacy_port" \
    HOMEFELLOW_LEGACY_STATE="$work/state-legacy" \
        cargo test -p homefellow-mailbox --test migration --quiet -- --ignored
}

# The deploy configuration, its placeholders filled for this machine: no account, no route (a custom domain
# can't be served locally), the build already made, and a name of its own. The limits are the deploy
# configuration's, with the start and recovery windows shortened to a few seconds so a test can wait one out.
window_ms=4000
starts=10
sed -e '/^account_id *=/d' -e '/^routes *= *\[/,/^\]/d' -e '/^\[build\]/d' -e '/^command *=/d' \
    -e "s|^main *=.*|main = \"$here/build/index.js\"|" -e '0,/^name *=/s|^name *=.*|name = "homefellow-mailbox-deploy-check"|' \
    wrangler.toml >"$work/wrangler.deploy-check.toml"
deploy_config=$(sed -n 's/^MAILBOX_CONFIG = """\(.*\)"""$/\1/p' wrangler.toml)
[ -n "$deploy_config" ] || { echo "wrangler.toml's MAILBOX_CONFIG isn't on one line between triple quotes" >&2; exit 1; }
grep -q "\"starts_per_window\": $starts," <<<"$deploy_config" || { echo "check.sh expects $starts starts a window" >&2; exit 1; }
local_config=$(sed -e "s/\"start_window_ms\": [0-9]*/\"start_window_ms\": $window_ms/" \
    -e "s/\"join_window_ms\": [0-9]*/\"join_window_ms\": $window_ms/" \
    -e "s/\"recovery_window_ms\": [0-9]*/\"recovery_window_ms\": $window_ms/" <<<"$deploy_config")

deploy_build_run() {
    echo "== the deploy build: wrangler dev with the deploy configuration on 127.0.0.1:$deploy_port"
    cd "$here"
    start deploy "$work/wrangler.deploy-check.toml" "$deploy_port" --var "MAILBOX_CONFIG:$local_config"
    wait_for "http://127.0.0.1:$deploy_port" "$work/deploy.log"
    cd "$root"
    HOMEFELLOW_DEPLOY_URL="http://127.0.0.1:$deploy_port" \
    HOMEFELLOW_DEPLOY_STATE="$work/state-deploy" \
    HOMEFELLOW_DEPLOY_WINDOW_MS="$window_ms" \
    HOMEFELLOW_DEPLOY_STARTS="$starts" \
        cargo test -p homefellow-mailbox --test deploy_build --quiet -- --ignored
}

status=0
with_one_rerun test_build_run || status=$?
with_one_rerun legacy_run || status=$?
with_one_rerun deploy_build_run || status=$?
if [ "$status" -eq 0 ]; then
    echo "== all passed"
fi
exit "$status"
