#!/usr/bin/env bash
# The wake relay's tests, all on this machine under `wrangler dev`: no account, no login, no Apple key, nothing
# deployed. Not part of scripts/test.sh, since it needs wrangler and takes a minute.
#
#   services/wake/check.sh
#
# 1. The Worker's own unit tests, natively, and clippy over it.
# 2. Builds the Worker as it would be deployed (no test hooks) and checks no test hook is in it; then with them.
#    The local observability store is turned off (X_LOCAL_OBSERVABILITY), as a deployment's is.
# 3. Makes a P-256 push key for the run, as Apple's .p8 is, and starts `wrangler dev` with the test build, Apple's
#    two services pointed at a scripted stand-in on 127.0.0.1 that the tests run (tests/common). Runs
#    tests/relay.rs against it, then checks the Worker's log (tests/relay.rs reads it).
# 4. Starts the deploy build under `wrangler dev` with the deploy configuration (wrangler.toml), its placeholders
#    filled for this machine, and runs tests/deploy_build.rs.
# 5. Stops every `wrangler dev` by its process id (each with what it started) however it ends, and removes
#    their state and the key.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
export PATH="$HOME/.cargo/bin:$HOME/.bun/bin:$HOME/.local/bin:$PATH"
export CARGO_PROFILE_DEV_DEBUG=0 WRANGLER_SEND_METRICS=false
# wrangler dev keeps every request's URL (and so every wake address) in a local observability store unless
# told not to; a deployment has invocation logs and traces off (wrangler.toml). tests/relay.rs checks it's off.
export X_LOCAL_OBSERVABILITY=false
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
        # Kept for looking into a failure; target/ isn't in Git. The key is never kept.
        mkdir -p "$here/target/check-logs"
        cp "$work"/*.log "$here/target/check-logs/" 2>/dev/null || true
        echo "logs kept in services/wake/target/check-logs" >&2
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
        if curl -s -o /dev/null -X POST "$url/w/0"; then
            return 0
        fi
        sleep 0.5
    done
    echo "wrangler dev didn't come up at $url:" >&2
    cat "$log" >&2
    return 1
}

# Starts a `wrangler dev` in a session of its own, from empty state. Arguments: a name for its log and state,
# the configuration, the port, then any more flags. At the default log level, so the Worker's own lines are kept.
start() {
    local name=$1 config=$2 port=$3
    shift 3
    rm -rf "$work/state-$name"
    WRANGLER_LOG_PATH="$work/debug-$name" setsid wrangler dev -c "$config" --ip 127.0.0.1 --port "$port" \
        --persist-to "$work/state-$name" --show-interactive-dev-session=false "$@" \
        >>"$work/$name.log" 2>&1 </dev/null &
    pids+=($!)
}

cd "$here"

echo "== the Worker's own unit tests, and clippy, natively"
cargo test --lib --quiet
cargo clippy --all-targets --quiet -- -D warnings
cargo clippy --all-targets --features test-hooks --quiet -- -D warnings

echo "== building the Worker as deployed (no test hooks)"
python3 -IB ../../scripts/build_paths.py worker >"$work/build.log" 2>&1 || { cat "$work/build.log" >&2; exit 1; }
hooks="wake-test-|/test/sweep|/test/limit-rows"
if grep -aEq "$hooks" build/index_bg.wasm build/index.js; then
    echo "the deploy build holds a test hook" >&2
    exit 1
fi

echo "== building the Worker with the test hooks"
worker-build --release -d build-local . --features test-hooks >"$work/build-local.log" 2>&1 || { cat "$work/build-local.log" >&2; exit 1; }
# So the check above means something: the names are findable when they're compiled in.
for name in wake-test-namespace wake-test-config wake-test-now wake-test-work /test/sweep /test/limit-rows; do
    grep -aq "$name" build-local/index_bg.wasm || { echo "the test build lacks $name: the search can't be trusted" >&2; exit 1; }
done

echo "== a push key for this run, as Apple's .p8 is (PKCS #8, P-256)"
openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256 -out "$work/key.p8" 2>/dev/null
openssl pkey -in "$work/key.p8" -pubout -out "$work/key.pub" 2>/dev/null
grep -q "BEGIN PRIVATE KEY" "$work/key.p8"

relay_port=$(free_port 8970)
apple_port=$(free_port $((relay_port + 1)))
deploy_port=$(free_port $((apple_port + 1)))
apple="http://127.0.0.1:$apple_port"
# Passed with --var rather than written to a file, so the key exists only in $work and the process.
apple_vars=(--var "APNS_KEY:$(cat "$work/key.p8")" --var "APNS_KEY_ID:ABC123DEFG" --var "APNS_TEAM_ID:TEAM456789"
    --var "APNS_PRODUCTION_URL:$apple/production" --var "APNS_SANDBOX_URL:$apple/sandbox")

export WAKE_APNS_PORT="$apple_port" WAKE_APNS_PUBLIC_KEY="$work/key.pub"

echo "== the test build: wrangler dev on 127.0.0.1:$relay_port, Apple's stand-in on 127.0.0.1:$apple_port"
start relay wrangler.local.toml "$relay_port" "${apple_vars[@]}"
wait_for "http://127.0.0.1:$relay_port" "$work/relay.log"
WAKE_URL="http://127.0.0.1:$relay_port" WAKE_LOG="$work/relay.log" WAKE_STATE="$work/state-relay" \
    cargo test --test relay --quiet -- --ignored --test-threads=8 --skip measure_reply_times
echo "== reply times: a real address against a made-up one in the same shard"
WAKE_URL="http://127.0.0.1:$relay_port" WAKE_LOG="$work/relay.log" WAKE_STATE="$work/state-relay" \
    cargo test --test relay --quiet -- --ignored --exact measure_reply_times --nocapture 2>&1 | grep "REPLY TIMES" || true
stop_all

# The deploy configuration, its placeholders filled for this machine: no account, no route (a custom domain
# can't be served locally), the build already made, and a name of its own. Its limits are the deploy ones.
sed -e '/^account_id *=/d' -e '/^routes *= *\[/,/^\]/d' -e '/^\[build\]/d' -e '/^command *=/d' \
    -e "s|^main *=.*|main = \"$here/build/index.js\"|" -e '0,/^name *=/s|^name *=.*|name = "homefellow-wake-deploy-check"|' \
    -e '/^APNS_PRODUCTION_URL *=/d' -e '/^APNS_SANDBOX_URL *=/d' \
    wrangler.toml >"$work/wrangler.deploy-check.toml"
grep -q '"ring_burst": 3,' "$work/wrangler.deploy-check.toml" || { echo "tests/deploy_build.rs expects a burst of 3" >&2; exit 1; }
grep -q '"registrations_burst": 30,' "$work/wrangler.deploy-check.toml" || { echo "tests/deploy_build.rs expects 30 registrations at once" >&2; exit 1; }

echo "== the deploy build: wrangler dev with the deploy configuration on 127.0.0.1:$deploy_port"
start deploy "$work/wrangler.deploy-check.toml" "$deploy_port" "${apple_vars[@]}"
wait_for "http://127.0.0.1:$deploy_port" "$work/deploy.log"
WAKE_URL="http://127.0.0.1:$deploy_port" WAKE_LOG="$work/deploy.log" \
    cargo test --test deploy_build --quiet -- --ignored

echo "== all passed"
