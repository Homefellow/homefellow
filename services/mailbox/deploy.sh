#!/usr/bin/env bash
# Builds, verifies, and deploys the Homefellow mailbox Cloudflare Worker without editing tracked wrangler.toml.
#
#   services/mailbox/deploy.sh --env staging [--dry-run] [--skip-check]
#   services/mailbox/deploy.sh --env prod [--dry-run] [--skip-check]
#
# Configuration (never edit tracked wrangler.toml with account-specific values):
#   CLOUDFLARE_ACCOUNT_ID         Optional account ID (otherwise wrangler uses `wrangler login`)
#   HOMEFELLOW_MAILBOX_HOST       Hostname for prod (default: mailbox.homefellow.org) or staging override
#   wrangler.local.override.toml  Optional gitignored override config in services/mailbox/
set -euo pipefail

usage() {
    cat <<'EOF'
Usage: services/mailbox/deploy.sh --env <staging|prod> [--dry-run] [--skip-check]

Options:
  --env, -e <staging|prod>  Target deployment environment (required).
  --dry-run                 Build, verify zero test-hooks, run `wrangler deploy --dry-run`,
                            and print post-deploy smoke checks without deploying.
  --skip-check              Skip running services/mailbox/check.sh before deploying.
  -h, --help                Show this help.

Environment:
  CLOUDFLARE_ACCOUNT_ID     Cloudflare account ID (optional if logged in via `wrangler login`).
  HOMEFELLOW_MAILBOX_HOST   Custom hostname (prod default: mailbox.homefellow.org;
                            staging default: mailbox-staging.homefellow.org).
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
    echo "==> running services/mailbox/check.sh"
    "$here/check.sh"
fi

ensure_worker_build
build_and_verify_worker "mailbox" 'homefellow-test-|hf-context|fail_write|abandon_upload|sweep_age|reset_mem|rows_written|on purpose|namespace"|"test"'

WORKER_TMP_CFG=""
trap '[ -n "${WORKER_TMP_CFG:-}" ] && rm -f "$WORKER_TMP_CFG"' EXIT

prepare_worker_deploy_config "$here" "$env_name" "mailbox.homefellow.org" "mailbox-staging.homefellow.org" \
    "${HOMEFELLOW_MAILBOX_HOST:-}" "${CLOUDFLARE_ACCOUNT_ID:-}"
host="$WORKER_DEPLOY_HOST"

run_worker_wrangler_deploy "$env_name" "$host" "$WORKER_DEPLOY_CFG" "$dry_run"

smoke_get="curl -sS https://${host}/v1/members"
smoke_post="curl -sS -X POST https://${host}/v1/members -d '{}'"

if [ "$dry_run" -eq 1 ]; then
    echo "==> [dry-run] post-deploy smoke checks (not executed):"
    echo "  $smoke_get   # expect bad_request: every request is a POST"
    echo "  $smoke_post  # expect bad_request: missing header Homefellow-Device (an unsigned request)"
    exit 0
fi

echo "==> post-deploy smoke checks against https://${host}"
get_body="$(curl -sS --max-time 20 "https://${host}/v1/members")"
grep -q "every request is a POST" <<< "$get_body" || {
    echo "smoke check failed: unexpected GET /v1/members response: $get_body" >&2
    exit 1
}
post_body="$(curl -sS --max-time 20 -X POST "https://${host}/v1/members" -d '{}')"
grep -q "missing header Homefellow-Device" <<< "$post_body" || {
    echo "smoke check failed: unexpected POST /v1/members response: $post_body" >&2
    exit 1
}
echo "OK: mailbox live and responding as expected at https://${host}"
