#!/usr/bin/env bash
# Shared deployment helpers for Rust Cloudflare Workers (services/mailbox and services/wake).
# Sourced by the deployment and local check scripts for both Workers.

readonly WRANGLER_VERSION="4.158.0"
readonly WORKER_BUILD_VERSION="0.8.7"

assert_no_test_hooks_in_toml() {
    local cfg="$1"
    if grep -v '^[[:space:]]*#' "$cfg" | grep -Eq '\btest-hooks\b'; then
        echo "REFUSING TO DEPLOY: $cfg enables test-hooks" >&2
        exit 1
    fi
}

worker_build_version() {
    worker-build --version 2>/dev/null | awk '{print $NF}'
}

# The development runtime is part of the integration test. Match the same
# pinned version on CI and locally, even with another wrangler on the PATH.
check_worker_tools() {
    local actual
    actual="$(wrangler --version 2>/dev/null || true)"
    if [[ "$actual" != "$WRANGLER_VERSION" ]]; then
        echo "Need wrangler $WRANGLER_VERSION on PATH. See the Worker README." >&2
        return 1
    fi
    if [[ "$(worker_build_version)" != "$WORKER_BUILD_VERSION" ]]; then
        echo "Need cargo install worker-build --version $WORKER_BUILD_VERSION --locked" >&2
        return 1
    fi
    echo "== local Worker checks with wrangler $actual and worker-build $WORKER_BUILD_VERSION"
}

ensure_worker_build() {
    echo "==> ensuring pinned worker-build $WORKER_BUILD_VERSION"
    local have_wb
    have_wb="$(worker_build_version || true)"
    if [ "$have_wb" != "$WORKER_BUILD_VERSION" ]; then
        cargo install -q worker-build --version "$WORKER_BUILD_VERSION" --locked
    fi
}

build_and_verify_worker() {
    local label="$1"
    local hooks_pattern="$2"
    echo "==> building $label Worker (release, no test-hooks)"
    python3 -IB ../../scripts/build_paths.py worker
    if grep -aEq "$hooks_pattern" build/index_bg.wasm build/index.js; then
        echo "REFUSING TO DEPLOY: compiled $label Worker contains test-hooks symbols:" >&2
        grep -aEo "$hooks_pattern" build/index_bg.wasm build/index.js | sort -u >&2
        exit 1
    fi
    echo "  OK compiled $label Worker has zero test-hooks"
}

# Sets WORKER_DEPLOY_CFG, WORKER_DEPLOY_HOST, and (if ephemeral) WORKER_TMP_CFG.
prepare_worker_deploy_config() {
    local service_dir="$1"
    local env_name="$2"
    local default_prod_host="$3"
    local default_staging_host="$4"
    local host_override="${5:-}"
    local account_id="${6:-}"

    WORKER_TMP_CFG=""
    local override="$service_dir/wrangler.local.override.toml"
    if [ -f "$override" ]; then
        if git -C "$service_dir" ls-files --error-unmatch "wrangler.local.override.toml" >/dev/null 2>&1; then
            echo "REFUSING TO DEPLOY: wrangler.local.override.toml must NOT be tracked in Git" >&2
            exit 1
        fi
        assert_no_test_hooks_in_toml "$override"
        if grep -v '^[[:space:]]*#' "$override" | grep -Eq '<[a-z-]+>'; then
            echo "REFUSING TO DEPLOY: $override still contains unresolved <...> placeholders" >&2
            exit 1
        fi
        # shellcheck disable=SC2034 # output variables read by sourcing deploy.sh
        WORKER_DEPLOY_CFG="$override"
        WORKER_DEPLOY_HOST="${host_override:-$(sed -n 's/.*pattern = "\([^"]*\)".*/\1/p' "$override" | head -1)}"
        return 0
    fi

    mkdir -p "$service_dir/.wrangler"
    WORKER_TMP_CFG="$service_dir/.wrangler/deploy-${env_name}-$$.toml"
    local base_cfg
    if [ "$env_name" = "staging" ]; then
        base_cfg="$service_dir/wrangler.staging.toml"
        WORKER_DEPLOY_HOST="${host_override:-$default_staging_host}"
    else
        base_cfg="$service_dir/wrangler.toml"
        WORKER_DEPLOY_HOST="${host_override:-$default_prod_host}"
    fi

    python3 -I - "$base_cfg" "$WORKER_TMP_CFG" "$WORKER_DEPLOY_HOST" "$account_id" <<'PY'
import pathlib
import re
import sys

src_path, dst_path, host, account_id = sys.argv[1:5]
lines = pathlib.Path(src_path).read_text(encoding="utf-8").splitlines(keepends=True)

out: list[str] = []
in_build = False
for line in lines:
    stripped = line.split("#", 1)[0].strip()
    if stripped.startswith("[") and stripped.endswith("]"):
        in_build = stripped == "[build]"
        if in_build:
            continue
    if in_build:
        continue
    if re.match(r'^\s*main\s*=\s*"build/index\.js"\s*$', stripped):
        line = 'main = "../build/index.js"\n'
    elif re.match(r'^\s*account_id\s*=\s*"<account-id>"\s*$', stripped):
        if account_id:
            line = f'account_id = "{account_id}"\n'
        else:
            continue
    elif 'pattern = "' in line:
        line = re.sub(r'pattern = "[^"]+"', f'pattern = "{host}"', line)
    out.append(line)

rendered = "".join(out)
active = "\n".join(l.split("#", 1)[0] for l in rendered.splitlines())
if re.search(r"<[a-z-]+>", active):
    sys.exit("rendered wrangler config still contains unresolved <...> placeholders")
pathlib.Path(dst_path).write_text(rendered, encoding="utf-8")
PY
    # shellcheck disable=SC2034 # output variable read by sourcing deploy.sh
    WORKER_DEPLOY_CFG="$WORKER_TMP_CFG"
}

run_worker_wrangler_deploy() {
    local env_name="$1"
    local host="$2"
    local deploy_cfg="$3"
    local dry_run="$4"

    echo "==> wrangler deploy (env=$env_name, host=$host, dry_run=$dry_run)"
    local wrangler_args=(deploy --config "$deploy_cfg")
    if [ "$dry_run" -eq 1 ]; then
        wrangler_args+=(--dry-run)
    fi
    wrangler "${wrangler_args[@]}"
}
