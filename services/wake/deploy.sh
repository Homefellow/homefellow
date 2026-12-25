#!/usr/bin/env bash
# Builds, verifies, and deploys the Homefellow wake relay Cloudflare Worker without editing tracked wrangler.toml.
#
#   services/wake/deploy.sh --env staging [--dry-run] [--skip-check]
#   services/wake/deploy.sh --env prod [--dry-run] [--skip-check]
#
# Configuration (never edit tracked wrangler.toml with account-specific values):
#   CLOUDFLARE_ACCOUNT_ID         Optional account ID (otherwise wrangler uses `wrangler login`)
#   HOMEFELLOW_WAKE_HOST          Hostname for prod (default: wake.homefellow.org) or staging override
#   wrangler.local.override.toml  Optional gitignored override config in services/wake/
set -euo pipefail

usage() {
    cat <<'EOF'
Usage: services/wake/deploy.sh --env <staging|prod> [--dry-run] [--skip-check]

Options:
  --env, -e <staging|prod>  Target deployment environment (required).
  --dry-run                 Build, verify zero test-hooks, run `wrangler deploy --dry-run`,
                            and print post-deploy smoke checks without deploying.
  --skip-check              Skip running services/wake/check.sh before deploying.
  -h, --help                Show this help.

Environment:
  CLOUDFLARE_ACCOUNT_ID     Cloudflare account ID (optional if logged in via `wrangler login`).
  HOMEFELLOW_WAKE_HOST      Custom hostname (prod default: wake.homefellow.org;
                            staging default: wake-staging.homefellow.org).
EOF
}

env_name=""
dry_run=0
skip_check=0

while [ "$#" -gt 0 ]; do
    case "$1" in
        --env|-e) env_name="${2:?missing value for --env}"; shift 2 ;;
        --dry-run) dry_run=1; shift ;;
        --skip-check) skip_check=1; shift ;;
        -h|--help) usage; exit 0 ;;
        *) echo "unknown option: $1" >&2; usage >&2; exit 64 ;;
    esac
done

case "$env_name" in
    staging|prod) ;;
    *) echo "required: --env staging or --env prod" >&2; usage >&2; exit 64 ;;
esac

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../.." && pwd)"
cd "$here"
export PATH="$HOME/.cargo/bin:$HOME/.bun/bin:$HOME/.local/bin:$PATH"

# shellcheck source=scripts/lib/worker-deploy.sh
source "$root/scripts/lib/worker-deploy.sh"

assert_no_test_hooks_in_toml "$here/wrangler.toml"
assert_no_test_hooks_in_toml "$here/wrangler.staging.toml"

if [ "$skip_check" -eq 0 ]; then
    echo "==> running services/wake/check.sh"
    "$here/check.sh"
fi

ensure_worker_build
build_and_verify_worker "wake" "wake-test-|/test/sweep|/test/limit-rows"

WORKER_TMP_CFG=""
trap '[ -n "${WORKER_TMP_CFG:-}" ] && rm -f "$WORKER_TMP_CFG"' EXIT

prepare_worker_deploy_config "$here" "$env_name" "wake.homefellow.org" "wake-staging.homefellow.org" \
    "${HOMEFELLOW_WAKE_HOST:-}" "${CLOUDFLARE_ACCOUNT_ID:-}"
host="$WORKER_DEPLOY_HOST"

run_worker_wrangler_deploy "$env_name" "$host" "$WORKER_DEPLOY_CFG" "$dry_run"

smoke_ring="curl -sS -o /dev/null -w '%{http_code}' -X POST https://${host}/w/0"
smoke_get="curl -sS -o /dev/null -w '%{http_code}' https://${host}/v1/register"

if [ "$dry_run" -eq 1 ]; then
    echo "==> [dry-run] post-deploy smoke checks (not executed):"
    echo "  $smoke_ring  # expect 204"
    echo "  $smoke_get   # expect 405"
    exit 0
fi

echo "==> post-deploy smoke checks against https://${host}"
ring_code="$(curl -sS --max-time 20 -o /dev/null -w '%{http_code}' -X POST "https://${host}/w/0")"
[ "$ring_code" = "204" ] || { echo "smoke check failed: POST /w/0 returned $ring_code, expected 204" >&2; exit 1; }
get_code="$(curl -sS --max-time 20 -o /dev/null -w '%{http_code}' "https://${host}/v1/register")"
[ "$get_code" = "405" ] || { echo "smoke check failed: GET /v1/register returned $get_code, expected 405" >&2; exit 1; }
echo "OK: wake relay live and responding as expected at https://${host} (POST /w/0 -> 204, GET /v1/register -> 405)"
