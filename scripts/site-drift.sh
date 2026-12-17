#!/usr/bin/env bash
set -euo pipefail

repo=${GITHUB_REPOSITORY:-corten-run/corten}
domain=${SITE_DOMAIN:-}
json_file=${SITE_DRIFT_JSON_FILE:-}

notice() {
  echo "::notice::$*"
}

fail() {
  echo "::error::$*"
  exit 1
}

if [[ -z ${SITE_HOST:-} ]]; then
  notice "SITE_HOST is unset; Site deploys are off, so live-site drift is skipped."
  exit 0
fi

[[ -n $domain ]] || fail "SITE_DOMAIN is unset while SITE_HOST is set."

active_runs() {
  local workflow=$1
  gh run list --repo "$repo" --workflow "$workflow" --branch main --limit 20 --json status \
    --jq 'any(.[]; .status == "queued" or .status == "in_progress" or .status == "requested" or .status == "waiting" or .status == "pending")'
}

if [[ $(active_runs site.yml) == true || $(active_runs site-machine.yml) == true ]]; then
  notice "A Site or Site machine run is queued or in progress; live-site drift is skipped."
  exit 0
fi

redeploy_suppressed=0
if [[ ${GITHUB_EVENT_NAME:-} == workflow_run && -n ${GITHUB_EVENT_PATH:-} && -f $GITHUB_EVENT_PATH ]]; then
  trigger_workflow=$(jq -r '.workflow_run.name // ""' "$GITHUB_EVENT_PATH")
  trigger_event=$(jq -r '.workflow_run.event // ""' "$GITHUB_EVENT_PATH")
  if [[ $trigger_workflow == Site && $trigger_event == workflow_dispatch ]]; then
    redeploy_suppressed=1
    echo "the completed Site redeploy was itself a workflow dispatch; a second dispatch is suppressed"
  fi
fi

if (( ! redeploy_suppressed )); then
  now=$(date +%s)
  while IFS= read -r started_at; do
    [[ -n $started_at ]] || continue
    started=$(date --date="$started_at" +%s)
    if (( now >= started && now - started < 10800 )); then
      redeploy_suppressed=1
      echo "a Site workflow_dispatch run on main started within the last three hours; a second dispatch is suppressed"
      break
    fi
  done < <(
    gh run list --repo "$repo" --workflow site.yml --event workflow_dispatch --branch main --limit 20 \
      --json startedAt --jq '.[].startedAt // empty'
  )
fi

# Keep this list in the workflow: GitHub's ordered paths filter and this comparison then have one
# source, including its exclusions. Git's glob pathspecs have the same include/exclude shape.
mapfile -d '' pathspecs < <(
  awk '
    /^    paths:/ { in_paths = 1; next }
    in_paths && /^  [^ ]/ { exit }
    in_paths && /^      - / {
      sub(/^      - /, "")
      sub(/^"/, "")
      sub(/"$/, "")
      sub(/^\047/, "")
      sub(/\047$/, "")
      if (substr($0, 1, 1) == "!") {
        printf ":(exclude,glob)%s\0", substr($0, 2)
      } else {
        printf ":(glob)%s\0", $0
      }
    }
  ' .github/workflows/site.yml
)
(( ${#pathspecs[@]} > 0 )) || fail "site.yml has no push path filter to derive site inputs from."

# First parent: a merged pull request is deployed as its merge commit (the push Site ran for),
# not as the branch commit that changed the files.
expected_commit=$(git log -1 --first-parent --format=%H origin/main -- "${pathspecs[@]}")
[[ $expected_commit =~ ^[0-9a-f]{40}$ ]] || fail "could not find the newest main commit touching site inputs."
expected_heat=${expected_commit:0:7}

if [[ -n $json_file ]]; then
  [[ -f $json_file ]] || fail "the supplied site JSON file does not exist: $json_file"
else
  json_file=$(mktemp)
  trap 'rm -f "$json_file"' EXIT
  curl --fail --silent --show-error --location --connect-timeout 5 --max-time 15 \
    --header 'Accept: application/json' "https://$domain/" > "$json_file"
fi

read -r served_heat served_release < <(jq -er '[.data.heat, .data.release] | @tsv' "$json_file")
served_heat=${served_heat//$'\r'/}
served_release=${served_release//$'\r'/}
[[ $served_heat =~ ^[0-9a-f]{7}$ ]] || fail "the live site returned an invalid heat: $served_heat"
[[ $served_release =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "the live site returned an invalid release: $served_release"

latest_tag=$(gh api "repos/$repo/releases/latest" --jq .tag_name)
[[ $latest_tag =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "the latest GitHub release has an invalid tag: $latest_tag"
expected_release=${latest_tag#v}
release_commit=$(git rev-parse --verify "$latest_tag^{commit}" 2>/dev/null) || fail "the latest release tag is not present in the checkout: $latest_tag"
served_commit=$(git rev-parse --verify "$served_heat^{commit}" 2>/dev/null) || fail "the live site heat is not a commit in main's history: $served_heat"

behind=0
if [[ $served_heat != "$expected_heat" ]]; then
  echo "site heat is behind: served $served_heat, expected $expected_heat ($expected_commit)"
  behind=1
else
  echo "site heat is current: served $served_heat, expected $expected_heat ($expected_commit)"
fi
if [[ $served_release != "$expected_release" ]]; then
  echo "site release is behind: served $served_release, expected $expected_release ($latest_tag)"
  behind=1
else
  echo "site release is current: served $served_release, expected $expected_release ($latest_tag)"
fi
if ! git merge-base --is-ancestor "$release_commit" "$served_commit"; then
  echo "site heat predates the latest release: served $served_heat, release commit $release_commit"
  behind=1
else
  echo "site heat includes the latest release commit: $release_commit"
fi

if (( behind )); then
  if (( redeploy_suppressed )); then
    fail "the live site is still behind after an earlier Site redeploy; no second dispatch was made (served heat=$served_heat, expected heat=$expected_heat; served release=$served_release, expected release=$expected_release)"
  fi
  if [[ ${SITE_DRIFT_NO_DISPATCH:-} == 1 ]]; then
    fail "the live site is behind (dispatch suppressed for a local dry run): served heat=$served_heat, expected heat=$expected_heat; served release=$served_release, expected release=$expected_release"
  fi
  gh workflow run site.yml --repo "$repo" --ref main
  fail "the live site is behind; Site was dispatched once to redeploy it (served heat=$served_heat, expected heat=$expected_heat; served release=$served_release, expected release=$expected_release)"
fi

echo "the live site is current: heat=$served_heat release=$served_release"
