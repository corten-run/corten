#!/usr/bin/env bash
set -euo pipefail

repo_root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
script=$repo_root/scripts/site-drift.sh
fixture_dir=$(mktemp -d)

cleanup() {
  rm -rf -- "$fixture_dir"
}
trap cleanup EXIT

pathspecs=(
  'examples/corten-site'
  ':!examples/corten-site/deploy/infra/**'
  ':!examples/corten-site/deploy/provision.sh'
  ':!examples/corten-site/deploy/nginx.conf'
  ':!examples/corten-site/deploy/corten-site.service'
  ':!examples/corten-site/deploy/README.md'
  'crates'
  'Cargo.toml'
  'Cargo.lock'
  'CHANGELOG.md'
  '.github/workflows/site.yml'
)
expected_commit=$(git -C "$repo_root" log -1 --first-parent --format=%H origin/main -- "${pathspecs[@]}")
expected_heat=${expected_commit:0:7}
older_heat=$(git -C "$repo_root" rev-parse --short=7 "$expected_commit^")
newer_commit=$(git -C "$repo_root" rev-parse 'HEAD^{commit}')
newer_heat=$(git -C "$repo_root" rev-parse --short=7 "$newer_commit")

write_json() {
  printf '{"data":{"heat":"%s","release":"%s"}}\n' "$1" "$2" > "$fixture_dir/site.json"
}

run_case() {
  local name=$1 expected_status=$2 heat=$3 release=$4 latest_tag=${5:-v0.5.0} main_ref=${6:-origin/main}
  write_json "$heat" "$release"
  local output status
  set +e
  output=$(
    cd "$repo_root"
    SITE_HOST=corten.run \
    SITE_DOMAIN=corten.run \
    GITHUB_REPOSITORY=corten-run/corten \
    SITE_DRIFT_JSON_FILE="$fixture_dir/site.json" \
    SITE_DRIFT_LATEST_TAG="$latest_tag" \
    SITE_DRIFT_MAIN_REF="$main_ref" \
    SITE_DRIFT_SKIP_GH_HISTORY=1 \
    SITE_DRIFT_NO_DISPATCH=1 \
    bash "$script" 2>&1
  )
  status=$?
  set -e
  if [[ $status -ne $expected_status ]]; then
    printf 'not ok - %s (status %s, expected %s)\n%s\n' "$name" "$status" "$expected_status" "$output"
    exit 1
  fi
  printf 'ok - %s\n' "$name"
}

run_case 'newer heat on main is accepted' 0 "$newer_heat" 0.5.0 v0.5.0 HEAD
run_case 'older heat is flagged' 1 "$older_heat" 0.5.0
run_case 'patch release version is accepted without main ancestry' 0 "$expected_heat" 0.3.2 v0.3.2
run_case 'served release ahead is accepted' 0 "$expected_heat" 0.3.3 v0.3.2
run_case 'served release behind is flagged' 1 "$expected_heat" 0.3.1 v0.3.2
