#!/usr/bin/env bash
set -euo pipefail

# Test-only overrides are SITE_DRIFT_JSON_FILE, SITE_DRIFT_LATEST_TAG,
# SITE_DRIFT_MAIN_REF, SITE_DRIFT_PRINT_PATHS=1, SITE_DRIFT_WORKFLOW_FILE, and
# SITE_DRIFT_SKIP_GH_HISTORY=1. SITE_DRIFT_NO_DISPATCH=1
# is also useful for a local dry run: it reports drift without starting Site.

repo=${GITHUB_REPOSITORY:-corten-run/corten}
domain=${SITE_DOMAIN:-}
json_file=${SITE_DRIFT_JSON_FILE:-}
main_ref=${SITE_DRIFT_MAIN_REF:-origin/main}
pathspec_file=
json_temp_file=
pathspecs=()

cleanup() {
  [[ -z $json_temp_file ]] || rm -f -- "$json_temp_file"
  [[ -z $pathspec_file ]] || rm -f -- "$pathspec_file"
}

trap cleanup EXIT

notice() {
  echo "::notice::$*"
}

fail() {
  echo "::error::$*"
  exit 1
}

parse_pathspecs() {
  pathspec_file=$(mktemp)
  if ! awk '
    function error(message) {
      print "::error::site.yml push paths: " message > "/dev/stderr"
      invalid = 1
    }
    function unquote(value) {
      if (value ~ /^".*"$/ || value ~ /^\047.*\047$/) {
        return substr(value, 2, length(value) - 2)
      }
      return value
    }
    function prefix(value) {
      sub(/\*+$/, "", value)
      return value
    }
    function strip_comment(value, i, c, quote, escaped) {
      for (i = 1; i <= length(value); i++) {
        c = substr(value, i, 1)
        if (escaped) {
          escaped = 0
          continue
        }
        if (quote == "\"" && c == "\\") {
          escaped = 1
          continue
        }
        if (quote == "") {
          if (c == "\"" || c == "\047") {
            quote = c
          } else if (c == "#" && i > 1 && substr(value, i - 1, 1) ~ /[[:space:]]/) {
            return substr(value, 1, i - 1)
          }
        } else if (c == quote) {
          quote = ""
        }
      }
      return value
    }
    /^  push:[[:space:]]*$/ {
      if (in_push) error("found a second push block")
      in_push = 1
      saw_push = 1
      next
    }
    in_push && in_paths && $0 ~ /^[[:space:]]*#/ { next }
    in_push && /^  [^[:space:]]/ {
      in_push = 0
      in_paths = 0
      next
    }
    in_push && /^    paths-ignore([[:space:]]*:|[[:space:]])/ {
      error("paths-ignore is not supported; use a block paths list")
      saw_paths_ignore = 1
      next
    }
    in_push && /^    paths:/ {
      if (saw_paths) error("found more than one paths block")
      saw_paths = 1
      if ($0 !~ /^    paths:[[:space:]]*$/) {
        error("paths must use a block sequence, not flow syntax")
        in_paths = 0
      } else {
        in_paths = 1
      }
      next
    }
    in_push && in_paths && /^    [^[:space:]]/ {
      in_paths = 0
      next
    }
    in_push && in_paths {
      if ($0 ~ /^[[:space:]]*$/) next
      if ($0 !~ /^      - /) {
        error("paths must contain only list entries")
        next
      }
      value = strip_comment(substr($0, 9))
      sub(/[[:space:]]+$/, "", value)
      value = unquote(value)
      if (value == "") {
        error("paths contains an empty pattern")
        next
      }
      if (substr(value, 1, 1) == "!") {
        saw_exclude = 1
        exclude_count++
        excludes[exclude_count] = substr(value, 2)
        exclude_prefixes[exclude_count] = prefix(excludes[exclude_count])
        printf ":(exclude,glob)%s\n", substr(value, 2)
      } else {
        for (i = 1; i <= exclude_count; i++) {
          value_prefix = prefix(value)
          if ((exclude_prefixes[i] != "" && index(value, exclude_prefixes[i]) == 1) ||
              (value_prefix != "" && index(excludes[i], value_prefix) == 1)) {
            error("an overlapping include follows an exclude; Git pathspecs cannot mirror GitHub ordered filters safely")
          }
        }
        printf ":(glob)%s\n", value
      }
      path_count++
      next
    }
    END {
      if (!saw_push) error("no push block was found")
      if (!saw_paths) error("no push paths block was found")
      if (saw_paths_ignore) error("paths-ignore is not supported")
      if (!path_count) error("the push paths block is empty")
      if (invalid) exit 1
    }
  ' "${SITE_DRIFT_WORKFLOW_FILE:-.github/workflows/site.yml}" > "$pathspec_file"; then
    fail "could not parse the push paths in site.yml."
  fi
  mapfile -t pathspecs < "$pathspec_file"
  (( ${#pathspecs[@]} > 0 )) || fail "site.yml has no push path filter to derive site inputs from."
}

parse_pathspecs
if [[ ${SITE_DRIFT_PRINT_PATHS:-} == 1 ]]; then
  printf '%s\n' "${pathspecs[@]}"
  exit 0
fi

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

if [[ ${SITE_DRIFT_SKIP_GH_HISTORY:-} != 1 ]]; then
  if [[ $(active_runs site.yml) == true || $(active_runs site-machine.yml) == true ]]; then
    notice "A Site or Site machine run is queued or in progress; live-site drift is skipped."
    exit 0
  fi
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

if (( ! redeploy_suppressed )) && [[ ${SITE_DRIFT_SKIP_GH_HISTORY:-} != 1 ]]; then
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

git rev-parse --verify "${main_ref}^{commit}" >/dev/null 2>&1 \
  || fail "the main comparison ref is not a commit: $main_ref"

# GitHub's ordered paths filter can re-include a path after an exclude; Git pathspecs do not have
# the same ordered-filter semantics. The check below catches only literal-prefix overlaps; the
# current site.yml has later unrelated includes after its excludes, so rejecting every later
# include would reject the workflow itself.
# First parent: a merged pull request is deployed as its merge commit (the push Site ran for),
# not as the branch commit that changed the files.
expected_commit=$(git log -1 --first-parent --format=%H "$main_ref" -- "${pathspecs[@]}")
[[ $expected_commit =~ ^[0-9a-f]{40}$ ]] || fail "could not find the newest main commit touching site inputs."
expected_heat=${expected_commit:0:7}

if [[ -n $json_file ]]; then
  [[ -f $json_file ]] || fail "the supplied site JSON file does not exist: $json_file"
else
  json_temp_file=$(mktemp)
  json_file=$json_temp_file
  curl --fail --silent --show-error --location --connect-timeout 5 --max-time 15 \
    --header 'Accept: application/json' "https://$domain/" > "$json_file"
fi

if ! served_values=$(jq -er '[.data.heat, .data.release] | @tsv' "$json_file"); then
  fail "the live site returned JSON that could not be parsed: $json_file"
fi
IFS=$'\t' read -r served_heat served_release <<< "$served_values"
served_heat=${served_heat//$'\r'/}
served_release=${served_release//$'\r'/}
[[ $served_heat =~ ^[0-9a-f]{7}$ ]] || fail "the live site returned an invalid heat: $served_heat"
[[ $served_release =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "the live site returned an invalid release: $served_release"

latest_tag=${SITE_DRIFT_LATEST_TAG:-}
if [[ -z $latest_tag ]]; then
  latest_tag=$(gh api "repos/$repo/releases/latest" --jq .tag_name)
fi
[[ $latest_tag =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "the latest GitHub release has an invalid tag: $latest_tag"
expected_release=${latest_tag#v}
release_commit=$(git rev-parse --verify "$latest_tag^{commit}" 2>/dev/null) || fail "the latest release tag is not present in the checkout: $latest_tag"
served_commit=$(git rev-parse --verify "$served_heat^{commit}" 2>/dev/null) || fail "the live site heat is not a commit in the checkout: $served_heat"
git merge-base --is-ancestor "$served_commit" "$main_ref" \
  || fail "the live site heat is not on the main branch history: $served_heat"

compare_versions() {
  local left=$1 right=$2
  local left_major left_minor left_patch right_major right_minor right_patch
  IFS=. read -r left_major left_minor left_patch <<< "$left"
  IFS=. read -r right_major right_minor right_patch <<< "$right"
  if (( 10#$left_major < 10#$right_major )); then
    echo -1
  elif (( 10#$left_major > 10#$right_major )); then
    echo 1
  elif (( 10#$left_minor < 10#$right_minor )); then
    echo -1
  elif (( 10#$left_minor > 10#$right_minor )); then
    echo 1
  elif (( 10#$left_patch < 10#$right_patch )); then
    echo -1
  elif (( 10#$left_patch > 10#$right_patch )); then
    echo 1
  else
    echo 0
  fi
}

heat_behind=0
if ! git merge-base --is-ancestor "$expected_commit" "$served_commit"; then
  echo "site heat is behind: served $served_heat, expected $expected_heat ($expected_commit)"
  heat_behind=1
else
  echo "site heat is current or newer: served $served_heat, expected $expected_heat ($expected_commit)"
fi
release_comparison=$(compare_versions "$served_release" "$expected_release")
release_behind=0
if [[ $release_comparison == -1 ]]; then
  echo "site release is behind: served $served_release, expected $expected_release ($latest_tag)"
  release_behind=1
else
  echo "site release is current or newer: served $served_release, expected $expected_release ($latest_tag)"
fi
if git merge-base --is-ancestor "$release_commit" "$main_ref"; then
  if ! git merge-base --is-ancestor "$release_commit" "$served_commit"; then
    echo "site heat predates the latest main release: served $served_heat, release commit $release_commit"
    heat_behind=1
  else
    echo "site heat includes the latest main release commit: $release_commit"
  fi
else
  echo "latest release tag $latest_tag is not on main; release version comparison is authoritative"
fi

if (( release_behind && !heat_behind )); then
  main_has_release=0
  if git cat-file -e "$main_ref:CHANGELOG.md" 2>/dev/null \
    && git show "$main_ref:CHANGELOG.md" | awk -v release="$expected_release" \
      'index($0, "## " release " (") == 1 { found = 1 } END { exit !found }'; then
    main_has_release=1
  fi
  if (( !main_has_release )); then
    fail "site release is behind, but main's CHANGELOG.md has no section for the latest release $latest_tag; the site heat is current, so no Site dispatch was made"
  fi
  fail "site release is behind while the site heat is current or newer; a redeploy cannot fix release-only drift, so no Site dispatch was made"
fi

if (( heat_behind )); then
  if (( ! redeploy_suppressed )) && [[ ${SITE_DRIFT_SKIP_GH_HISTORY:-} != 1 ]]; then
    # A dispatch that succeeded from a commit holding everything expected, while the site is still
    # behind, would only be repeated: stop there. An older dispatch (one before the expected
    # commit) does not stop a redeploy, so a later failed push run is still recovered.
    last_dispatch_head=$(gh run list --repo "$repo" --workflow site.yml --event workflow_dispatch --branch main --limit 1 \
      --json status,conclusion,headSha --jq '.[] | select(.status == "completed" and .conclusion == "success") | .headSha')
    if [[ $last_dispatch_head =~ ^[0-9a-f]{40}$ ]] \
      && git merge-base --is-ancestor "$expected_commit" "$last_dispatch_head" 2>/dev/null; then
      redeploy_suppressed=1
      echo "the most recent Site workflow_dispatch succeeded from $last_dispatch_head, which holds the expected commit, and the site is still behind; a second dispatch is suppressed"
    fi
  fi
  if (( redeploy_suppressed )); then
    fail "the live site is still behind after an earlier Site workflow_dispatch; no second dispatch was made (served heat=$served_heat, expected heat=$expected_heat; served release=$served_release, expected release=$expected_release)"
  fi
  if [[ ${SITE_DRIFT_NO_DISPATCH:-} == 1 ]]; then
    fail "the live site is behind (dispatch suppressed for a local dry run): served heat=$served_heat, expected heat=$expected_heat; served release=$served_release, expected release=$expected_release"
  fi
  gh workflow run site.yml --repo "$repo" --ref main
  fail "the live site is behind; Site was dispatched once to redeploy it (served heat=$served_heat, expected heat=$expected_heat; served release=$served_release, expected release=$expected_release)"
fi

echo "the live site is current: heat=$served_heat release=$served_release"
