#!/usr/bin/env bash
set -euo pipefail

repo_root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
script=$repo_root/scripts/site-drift.sh
fixture_dir=$(mktemp -d)

cleanup() {
  rm -rf -- "$fixture_dir"
}
trap cleanup EXIT

parser_fixture=$fixture_dir/site.yml
cat > "$parser_fixture" <<'EOF'
on:
  push:
    paths:
      # A comment at the list indentation stays inside paths.
      - "one#literal" # A trailing comment is not part of the pattern.
        # A more deeply indented comment is also ignored.
      - "!excluded/**"
    # This comment is still inside the push mapping.
      - other
EOF
mapfile -t parser_paths < <(
  cd "$repo_root"
  SITE_DRIFT_NO_DISPATCH=1 SITE_DRIFT_PRINT_PATHS=1 SITE_DRIFT_WORKFLOW_FILE="$parser_fixture" bash "$script"
)
[[ ${#parser_paths[@]} -eq 3 ]] || { printf 'parser fixture returned %s paths\n' "${#parser_paths[@]}"; exit 1; }
[[ ${parser_paths[0]} == ':(glob)one#literal' ]] || { printf 'unexpected first parser path: %s\n' "${parser_paths[0]}"; exit 1; }
[[ ${parser_paths[1]} == ':(exclude,glob)excluded/**' ]] || { printf 'unexpected second parser path: %s\n' "${parser_paths[1]}"; exit 1; }
[[ ${parser_paths[2]} == ':(glob)other' ]] || { printf 'unexpected third parser path: %s\n' "${parser_paths[2]}"; exit 1; }

overlap_fixture=$fixture_dir/overlap.yml
cat > "$overlap_fixture" <<'EOF'
on:
  push:
    paths:
      - "!**"
      - other
EOF
if (
  cd "$repo_root"
  SITE_DRIFT_NO_DISPATCH=1 SITE_DRIFT_PRINT_PATHS=1 SITE_DRIFT_WORKFLOW_FILE="$overlap_fixture" bash "$script"
) >/dev/null 2>&1; then
  echo 'not ok - an include after an exclude of everything is refused'
  exit 1
fi
echo 'ok - an include after an exclude of everything is refused'

mapfile -t pathspecs < <(
  cd "$repo_root"
  SITE_DRIFT_NO_DISPATCH=1 SITE_DRIFT_PRINT_PATHS=1 bash "$script"
)
(( ${#pathspecs[@]} > 0 )) || { echo 'site drift parser returned no pathspecs'; exit 1; }
expected_commit=$(git -C "$repo_root" log -1 --first-parent --format=%H origin/main -- "${pathspecs[@]}")
expected_heat=${expected_commit:0:7}
older_heat=$(git -C "$repo_root" rev-parse --short=7 "$expected_commit^")
newer_commit=$(git -C "$repo_root" rev-parse 'HEAD^{commit}')
newer_heat=$(git -C "$repo_root" rev-parse --short=7 "$newer_commit")

write_json() {
  printf '{"data":{"heat":"%s","release":"%s"}}\n' "$1" "$2" > "$fixture_dir/site.json"
}

run_case() {
  local name=$1 expected_status=$2 heat=$3 release=$4 expected_line=$5 latest_tag=${6:-v0.5.0} main_ref=${7:-origin/main}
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
  if [[ -n $expected_line ]] && ! grep -Fq -- "$expected_line" <<< "$output"; then
    printf 'not ok - %s (missing reason %s)\n%s\n' "$name" "$expected_line" "$output"
    exit 1
  fi
  printf 'ok - %s\n' "$name"
}

run_case 'newer heat on main is accepted' 0 "$newer_heat" 0.5.0 'the live site is current' v0.5.0 HEAD
run_case 'older heat is flagged' 1 "$older_heat" 0.5.0 'site heat is behind'
run_case 'patch release version is accepted without main ancestry' 0 "$expected_heat" 0.3.2 'the live site is current' v0.3.2 HEAD
run_case 'served release ahead is accepted' 0 "$expected_heat" 0.3.3 'the live site is current' v0.3.2 HEAD
run_case 'served release behind with current heat is not dispatched' 1 "$expected_heat" 0.3.1 'no Site dispatch was made' v0.3.2 HEAD
patch_expected_commit=$(git -C "$repo_root" log -1 --first-parent --format=%H v0.4.0 -- "${pathspecs[@]}")
patch_expected_heat=${patch_expected_commit:0:7}
run_case 'release behind with current heat names the missing changelog' 1 "$patch_expected_heat" 0.4.0 "main's CHANGELOG.md has no section for the latest release" v0.5.0 v0.4.0
