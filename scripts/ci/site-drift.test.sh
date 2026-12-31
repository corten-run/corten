#!/usr/bin/env bash
set -euo pipefail

repo_root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
script=$repo_root/scripts/ci/site-drift.sh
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
run_case 'patch release version is accepted without main ancestry' 0 "$expected_heat" 0.3.2 'the live site is current' v0.3.2
run_case 'a release that is not published is flagged' 1 "$expected_heat" 0.3.3 'the site names release 0.3.3; the last one published is 0.3.2' v0.3.2
run_case 'an older release than the last published one is flagged' 1 "$expected_heat" 0.3.1 'the site names release 0.3.1; the last one published is 0.3.2' v0.3.2

# The redeploys, against a `gh` that answers from files and records what it was asked to start.
mkdir "$fixture_dir/bin"
cat > "$fixture_dir/bin/gh" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
filter=
arguments=("$@")
for (( i = 0; i < ${#arguments[@]}; i++ )); do
  [[ ${arguments[i]} != --jq ]] || filter=${arguments[i + 1]}
done
case "$1 $2 $*" in
  "api repos/"*) jq -r "$filter" "$GH_FIXTURES/release.json" ;;
  "run list "*"--json status "*) echo false ;;
  "run list "*) [[ ! -e $GH_FIXTURES/unlisted ]] || { echo 'HTTP 502' >&2; exit 1; }
    jq -r "$filter" "$GH_FIXTURES/dispatches.json" ;;
  "workflow run "*) echo "$*" >> "$GH_FIXTURES/started" ;;
  *) echo "unexpected gh $*" >&2; exit 1 ;;
esac
EOF
chmod +x "$fixture_dir/bin/gh"

ago() {
  date --utc --date="$1 ago" +%Y-%m-%dT%H:%M:%SZ
}

# name, status, starts a deploy (1 or 0), the workflow that ran before the check, the heat and
# release served, how long ago 0.3.2 was published, how long ago Site was last dispatched (none: -),
# how the workflow ended, and what started it
redeploy_case() {
  local name=$1 expected_status=$2 expected_starts=$3 trigger=$4 heat=$5 release=$6 published=$7 dispatched=$8 conclusion=${9:-success} event=${10:-push}
  write_json "$heat" "$release"
  printf '{"tag_name":"v0.3.2","published_at":"%s"}\n' "$(ago "$published")" > "$fixture_dir/release.json"
  if [[ $dispatched == - ]]; then
    echo '[]' > "$fixture_dir/dispatches.json"
  else
    printf '[{"startedAt":"%s","conclusion":"success","headSha":"%s"}]\n' "$(ago "$dispatched")" "$newer_commit" > "$fixture_dir/dispatches.json"
  fi
  printf '{"workflow_run":{"name":"%s","event":"%s","conclusion":"%s"}}\n' "$trigger" "$event" "$conclusion" > "$fixture_dir/event.json"
  : > "$fixture_dir/started"
  local output status starts
  set +e
  output=$(
    cd "$repo_root"
    PATH="$fixture_dir/bin:$PATH" \
    GH_FIXTURES="$fixture_dir" \
    GITHUB_EVENT_NAME=workflow_run \
    GITHUB_EVENT_PATH="$fixture_dir/event.json" \
    SITE_HOST=corten.run \
    SITE_DOMAIN=corten.run \
    GITHUB_REPOSITORY=corten-run/corten \
    SITE_DRIFT_JSON_FILE="$fixture_dir/site.json" \
    bash "$script" 2>&1
  )
  status=$?
  set -e
  starts=$(wc -l < "$fixture_dir/started")
  if [[ $status -ne $expected_status || $starts -ne $expected_starts ]]; then
    printf 'not ok - %s (status %s, expected %s; %s deploys started, expected %s)\n%s\n' \
      "$name" "$status" "$expected_status" "$starts" "$expected_starts" "$output"
    exit 1
  fi
  printf 'ok - %s\n' "$name"
}

redeploy_case 'a release just published starts a deploy and passes' 0 1 Release "$expected_heat" 0.3.1 '1 minute' -
redeploy_case 'a deploy from before the release was published stops no redeploy' 0 1 Release "$expected_heat" 0.3.1 '1 minute' '1 hour'
redeploy_case 'an old deploy from before the release stops none either' 1 1 Site "$expected_heat" 0.3.1 '4 hours' '5 hours'
redeploy_case 'a site that names an unpublished release is redeployed' 1 1 Site "$expected_heat" 0.3.3 '2 days' -
redeploy_case 'a deploy since the release is not repeated within three hours' 1 0 Site "$expected_heat" 0.3.1 '2 hours' '1 hour'
redeploy_case 'a deploy that did not help is not repeated' 1 0 Site "$expected_heat" 0.3.1 '2 days' '1 day'
redeploy_case 'a heat behind is redeployed' 1 1 Site "$older_heat" 0.3.2 '2 days' -
redeploy_case 'a heat behind is not redeployed twice in three hours' 1 0 Site "$older_heat" 0.3.2 '2 days' '1 hour'
redeploy_case 'a current site starts nothing' 0 0 Release "$expected_heat" 0.3.2 '1 minute' -
redeploy_case 'a deploy by hand that a release overtook is followed by one' 1 1 Site "$expected_heat" 0.3.1 '10 minutes' '20 minutes' success workflow_dispatch
redeploy_case 'a deploy by hand since the release is not repeated' 1 0 Site "$expected_heat" 0.3.1 '20 minutes' '10 minutes' success workflow_dispatch
redeploy_case 'a Release run that failed does not pass a wrong name' 1 1 Release "$expected_heat" 0.3.3 '2 days' - failure
touch "$fixture_dir/unlisted"
redeploy_case 'deploys GitHub does not list start none' 1 0 Site "$older_heat" 0.3.2 '2 days' '1 hour'
rm "$fixture_dir/unlisted"
