#!/bin/bash
# What the hosted job builds, what it runs and when it stops (.github/workflows/request-cost.yml;
# README.md, The hosted job). It gives no verdict: compare.mjs reads what this leaves.
#
# bash job.sh build <directory>
#   In a checkout of a pull request's merge: builds the probe against the merge base of the
#   merge's parents and then against its second parent, the head, both in <directory> (outside
#   the checkout and any git repository, as build.sh requires). Leaves each build's commit at
#   <directory>/<base|head>/commit and what the build printed at build.log beside it, and for a
#   build that built, its probe's SHA-256 at sha256, which compare.mjs reads to tell one binary
#   from two. An unsuccessful build leaves its error or timeout's status and timing at
#   <directory>/<side>/unbuilt (see compare.mjs's STOPPED) and fails nothing here.
#   Exit status 1, with nothing built, when there is no merge base.
# bash job.sh read <directory> <cpu> [--reuse-identical [--part kept|turnover]]
#   Each build's switch capability, then the kept answers and readings (including idle) on both
#   sides, then the turnover answers and readings. `compare.mjs --readings` names the runs.
#   Each runs on base then head, the probe held to <cpu>. Clears both builds' previous evidence
#   first. A build with `unbuilt` is not run at all, whatever it left.
#   With --reuse-identical, check fresh checksums and, for matching probes, the capability
#   records. Record the selected collection mode and collect head alone only when both agree.
#   --part selects a disjoint subset of the hosted plan in a separate build-directory copy.
#   Just before launching timeout, sample the clock and skip the run if it is at or past
#   STOP_AT (seconds since the epoch, required); otherwise the limit is the time left at that
#   sample, at most 120 seconds, with 10 seconds' grace before KILL. A run that fails or is
#   stopped gave no figure: what it printed is removed, why is added to
#   <file>.refused, a line an attempt, and it is taken again, once. No run is taken again for
#   its figure.
# bash job.sh diagnose <directory> <cpu> <new-diagnostic-directory>
#   The separate observer-on idle plan, with the same bounds and both builds, but no
#   answer captures, request counts or allocation profiles. Never reuses a diagnostic directory.
#
# bash job.sh build-release <new-directory> vX.Y.Z <candidate-commit>
# bash job.sh read-release <directory> <cpu>
#   The local release pair, not the pull request's merge parents. read-release uses the same
#   bounded runner and ordinary captures for equivalent work. The version-bound oracle captures
#   only documented changed answers separately; node release.mjs report verifies completeness.
set -eo pipefail

usage() { echo "usage: bash job.sh build <directory> | bash job.sh read <directory> <cpu> [--reuse-identical [--part kept|turnover]] | bash job.sh diagnose <directory> <cpu> <new-diagnostic-directory> | bash job.sh build-release <new-directory> vX.Y.Z <candidate-commit> | bash job.sh read-release <directory> <cpu>" >&2; exit 2; }
kit=$(cd "$(dirname "$0")" && pwd -P)
builds=${2:-}

lock_writer() {
  [ -d "$builds" ] || { echo "::error::Request Cost build directory does not exist" >&2; exit 1; }
  # Lock the directory itself, so every writer opens the same inode without leaving a marker.
  exec {writer_lock}<"$builds"
  if ! flock -n "$writer_lock"; then
    echo "::error::another Request Cost writer holds this directory" >&2
    exit 1
  fi
}

require_ordinary_directory() {
  if [ -e "$builds/release-pair.json" ]; then
    echo "::error::use the release commands with a release directory" >&2
    exit 1
  fi
}

run_timed() {
  local limit=$1 start end status=0
  shift
  timeout_report=
  read -r start _ < /proc/uptime
  timeout -k 10 "$limit" "$@" || status=$?
  if [ "$status" = 124 ] || [ "$status" = 137 ]; then
    read -r end _ < /proc/uptime
    # Uptime gives hundredths of a second. Neither the status nor the elapsed time proves a deadline fired.
    timeout_report="status $status after $(((10#${end/./} - 10#${start/./}) / 100)) s (limit $limit s)"
  fi
  return "$status"
}

case "${1:-}" in
build|build-release)
  if [ "$1" = build-release ]; then
    [ $# -eq 4 ] && [ -n "$builds" ] || usage
    pair=$(node "$kit/release.mjs" pair "$3" "$4")
    mkdir -- "$builds"
    lock_writer
    # An ordinary writer may have taken and released the lock after mkdir.
    occupied=$(find "$builds/." -mindepth 1 -maxdepth 1 -printf x -quit)
    if [ -n "$occupied" ]; then
      echo "::error::release build directory is no longer empty" >&2
      exit 1
    fi
    printf '%s\n' "$pair" > "$builds/release-pair.json"
    base=$(node -p 'JSON.parse(require("node:fs").readFileSync(process.argv[1], "utf8")).base' "$builds/release-pair.json")
    head=$4
  else
    [ $# -eq 2 ] && [ -n "$builds" ] || usage
    # The checkout's second parent is the head, and the merge base of its parents is where the
    # head left the base's branch.
    base=$(git merge-base 'HEAD^1' 'HEAD^2') || base=
    if [ -z "$base" ]; then
      echo "::error::the checkout is not the pull request's merge, or its parents have no merge base, so there is no commit to count the head against"
      exit 1
    fi
    head=$(git rev-parse 'HEAD^2')
    mkdir -p -- "$builds"
    lock_writer
    require_ordinary_directory
    # This invocation can replace the build records underneath earlier readings.
    rm -f -- "$builds/collection"
  fi
  for side in base head; do
    commit=$base
    if [ "$side" = head ]; then commit=$head; fi
    mkdir -p "$builds/$side"
    rm -f -- "$builds/$side/unbuilt" "$builds/$side/sha256"
    echo "$commit" > "$builds/$side/commit"
    began=$SECONDS
    status=0
    # Only the stand-in tests shorten the hosted job's 420-second build limit.
    run_timed "${REQUEST_COST_BUILD_LIMIT:-420}" sh "$kit/build.sh" "$commit" "$builds" > "$builds/$side/build.log" 2>&1 || status=$?
    cat "$builds/$side/build.log"
    if [ -n "$timeout_report" ]; then
      echo "the build ended with $timeout_report" > "$builds/$side/unbuilt"
    elif [ "$status" != 0 ]; then
      echo "the build failed, $(tail -n 1 "$builds/$side/build.log")" > "$builds/$side/unbuilt"
    fi
    if [ -e "$builds/$side/unbuilt" ]; then
      echo "::warning::the probe did not build against $side $commit"
    elif [ -f "$builds/bin/$commit" ]; then
      sha256sum < "$builds/bin/$commit" | cut -c 1-64 > "$builds/$side/sha256"
      echo "the probe built against $side: sha256 $(cat "$builds/$side/sha256")"
    fi
    echo "build $side $((SECONDS - began))" >> "$builds/seconds"
    if [ "$1" = build-release ]; then
      [ -f "$builds/$side/sha256" ] || exit 1
      cp "$builds/bin/$commit.own-http1" "$builds/$side/own-http1"
    fi
  done
  ;;
read|read-release|diagnose)
  mode=$1
  releasing=no
  part=()
  if [ "$mode" = read-release ]; then
    [ $# -eq 3 ] || usage
    mode=read
    releasing=yes
  fi
  if [ "$mode" = read ]; then
    case $# in
      3) ;;
      4) [ "$4" = --reuse-identical ] || usage ;;
      6)
        [ "$4" = --reuse-identical ] && [ "$5" = --part ] || usage
        case "$6" in kept|turnover) part=(--part "$6") ;; *) usage ;; esac
        ;;
      *) usage ;;
    esac
  else
    [ $# -eq 4 ] || usage
  fi
  cpu=$3
  : "${STOP_AT:?job.sh $mode: STOP_AT is not set}"
  if [ "$mode" = read ]; then
    lock_writer
    if [ "$releasing" = yes ]; then
      [ -f "$builds/release-pair.json" ] || { echo "::error::read-release requires a release build directory" >&2; exit 1; }
    else
      require_ordinary_directory
    fi
  fi
  # A build's probe, or nothing: for a build with `unbuilt`, though a build that was stopped
  # may have left a binary.
  probe() {
    [ ! -e "$builds/$1/unbuilt" ] && [ -f "$builds/$1/commit" ] || return 0
    local binary
    binary=$builds/bin/$(cat "$builds/$1/commit")
    if [ -x "$binary" ]; then echo "$binary"; fi
  }
  release_probe() {
    local side=$1 binary digest
    binary=$builds/bin/${release_commits[$side]}
    if [ -x "$binary" ] && digest=$(sha256sum < "$binary") &&
       [ "${digest%% *}" = "${release_checksums[$side]}" ] &&
       printf '%s\n' "${release_switches[$side]}" | cmp -s -- - "$binary.own-http1"; then
      echo "$binary"
    else
      echo "The $side probe no longer matches release collection" >&2
      return 1
    fi
  }
  within() {
    local left=$((STOP_AT - $(date +%s))) status=0
    reading_end=
    if [ "$left" -le 0 ]; then echo "not attempted, the job's time for readings was spent" >&2; return 1; fi
    if [ "$left" -gt 120 ]; then left=120; fi
    run_timed "$left" "$@" || status=$?
    if [ -n "$timeout_report" ]; then
      reading_end="Error: the reading ended with $timeout_report"
      echo "$reading_end" >&2
    fi
    return "$status"
  }
  # Ordinary comparisons require one collection mode for the pair. A release pins the
  # per-side modes in its own plan and uses only those modes for the collection.
  unset REQUEST_COST_NATIVE
  if [ "$releasing" = no ]; then
    for side in base head; do
      binary=$(probe "$side")
      if [ -n "$binary" ] && printf 'native\n' | cmp -s -- - "$binary.own-http1"; then
        export REQUEST_COST_NATIVE=1
      fi
    done
    if [ "${REQUEST_COST_NATIVE:-}" = 1 ]; then
      for side in base head; do
        binary=$(probe "$side")
        if [ -n "$binary" ] && ! { printf 'with\n' | cmp -s -- - "$binary.own-http1" || printf 'native\n' | cmp -s -- - "$binary.own-http1"; }; then
          echo "::error::both probes must support the native connection for a native-only comparison" >&2
          exit 1
        fi
      done
      echo "Both probes use Corten's native connection in all reading slots."
    fi
  fi
  collect() {
    local side=$1 source
    shift
    if [ "$releasing" = yes ]; then
      REQUEST_COST_NATIVE=${release_modes[$side]} within "$@"
    elif [ "$2" = "$kit/count.mjs" ]; then
      source=$(cat "$builds/$side/commit") || return
      REQUEST_COST_SOURCE_COMMIT=$source within "$@"
    else
      within "$@"
    fi
  }
  output=$builds
  sides=(base head)
  historical_args=()
  if [ "$mode" = read ]; then
    plan=readings
    if [ "$releasing" = yes ]; then
      changed=$(node "$kit/release.mjs" changed "$builds")
      common_historical=$(node "$kit/release.mjs" matching-historical "$builds")
      if [ -n "$common_historical" ]; then historical_args=(--historical-v031 "$common_historical"); fi
      rm -f -- "$output/release-complete" "$output/release-readings" "$output/release-answers" "$output/release-reading.tmp"
      node "$kit/release.mjs" plan "$builds" > "$output/$plan"
    else
      node "$kit/compare.mjs" --readings "${part[@]}" > "$output/$plan"
    fi
    groups=$(node -p 'const {cases} = require(process.argv[1]); [false, true].map(turn => Object.keys(cases).filter(name => Boolean(cases[name].turnover) === turn).join(",")).join(" ")' "$kit/requests.mjs")
    kept=${groups%% *}
    turnover=${groups#* }
    IFS=, read -r -a cases <<< "$kept,$turnover"
    case "${part[1]:-}" in
      kept) turnover= ;;
      turnover) kept= ;;
    esac
    rm -f -- "$builds/collection"
    # Clear both sides before looking for a probe or checking the cutoff. Keep unrelated captures,
    # commits, checksums and build logs.
    for side in base head; do
      at=$builds/$side
      evidence=()
      if [ "$releasing" = no ]; then evidence+=("$at/own-http1"); fi
      for name in "${cases[@]}"; do
        evidence+=("$at/answers/$name.http.connection" "$at/answers/$name.http" "$at/answers/$name.unsupported")
      done
      while read -r file _; do
        evidence+=("$at/$file" "$at/$file.refused" "$at/$file.said")
      done < "$output/$plan"
      rm -f -- "${evidence[@]}"
    done
    if [ "$releasing" = no ]; then
      for side in base head; do
        binary=$(probe "$side")
        if [ -n "$binary" ] && [ -f "$binary.own-http1" ]; then cp "$binary.own-http1" "$builds/$side/own-http1"; fi
      done
    else
      pinned=$(node "$kit/release.mjs" begin "$builds")
      release_id=${pinned%%$'\n'*}
      declare -A release_commits release_checksums release_switches release_modes
      while read -r side commit checksum capability native; do
        release_commits[$side]=$commit
        release_checksums[$side]=$checksum
        release_switches[$side]=$capability
        release_modes[$side]=$native
      done <<< "${pinned#*$'\n'}"
      if [ "${release_modes[base]}" != "${release_modes[head]}" ]; then
        echo "Release: unsuffixed slots compare the tag on hyper and the candidate on Corten's native connection."
      fi
      unchanged() {
        node -p 'process.argv[1].split(",").filter(name => !process.argv[2].split(",").includes(name)).join(",")' "$1" "$changed"
      }
      kept=$(unchanged "$kept")
      turnover=$(unchanged "$turnover")
      for side in base head; do
        within node "$kit/release.mjs" capture "$builds" "$side" "$cpu" "${release_checksums[$side]}" "${release_switches[$side]}" "$release_id"
      done
    fi
    if [ "${4:-}" = --reuse-identical ]; then
      declare -A digests=([base]=unbuilt [head]=unbuilt)
      # Build failures keep their ordinary report. An executable that contradicts its build's
      # saved checksum is not evidence for either a single reading or a two-build comparison.
      for side in base head; do
        binary=$(probe "$side")
        if [ -z "$binary" ]; then
          if [ -f "$builds/$side/unbuilt" ]; then continue; fi
          echo "::error::the $side build has no executable probe" >&2
          exit 1
        fi
        digest=$(sha256sum < "$binary")
        digests[$side]=${digest%% *}
        if ! printf '%s\n' "${digests[$side]}" | cmp -s -- - "$builds/$side/sha256"; then
          echo "::error::the $side probe does not match its build checksum" >&2
          exit 1
        fi
      done
      if [ "${digests[base]}" != unbuilt ] && [ "${digests[base]}" = "${digests[head]}" ]; then
        # The kit uses this sidecar when invoking the same bytes with the own HTTP/1 switch.
        # Both probes use the same kit, CPU, allocator and environment in this job.
        capability=$builds/head/own-http1
        if ! cmp -s -- "$builds/base/own-http1" "$capability" ||
           ! { printf 'with\n' | cmp -s -- - "$capability" || printf 'without\n' | cmp -s -- - "$capability" || printf 'native\n' | cmp -s -- - "$capability"; }; then
          echo "::error::identical probes do not have matching valid HTTP/1 capability records" >&2
          exit 1
        fi
        printf 'single %s %s\n' "${digests[head]}" "$(cat "$capability")" > "$builds/collection"
        sides=(head)
        echo "Both builds produced the same verified probe; collecting one set of readings."
      else
        printf 'pair %s %s\n' "${digests[base]}" "${digests[head]}" > "$builds/collection"
      fi
    fi
    capture_answers() {
      local group=$1 phase=$2 side binary digests started=$SECONDS
      [ -n "$group" ] || return 0
      for side in "${sides[@]}"; do
        if [ "$releasing" = yes ]; then
          binary=$(release_probe "$side") || return 1
        else
          binary=$(probe "$side")
        fi
        [ -n "$binary" ] || continue
        if [ "$releasing" = yes ]; then
          if ! digests=$(collect "$side" node "$kit/count.mjs" "$binary" --cpu "$cpu" --answers "$builds/$side/answers" --cases "$group" --answer-digests "$release_id" "${historical_args[@]}" < /dev/null); then
            echo "::warning::not every answer from $side"
            return 1
          fi
          printf '%s\n' "$digests" | within node "$kit/release.mjs" record-answers "$builds" "$side" "$phase" "$release_id" || return 1
        elif ! collect "$side" node "$kit/count.mjs" "$binary" --cpu "$cpu" --answers "$builds/$side/answers" --cases "$group" < /dev/null; then
          echo "::warning::not every answer from $side"
        fi
      done
      answers_seconds=$((answers_seconds + SECONDS - started))
    }
    answers_seconds=0
    capture_answers "$kept" kept
  else
    output=$4
    if ! mkdir -- "$output"; then
      echo "job.sh diagnose: give a new diagnostic directory" >&2
      exit 1
    fi
    declare -A diagnostic_probes
    for side in base head; do
      binary=$(probe "$side")
      if [ -z "$binary" ]; then
        echo "job.sh diagnose: no executable probe for $side" >&2
        exit 1
      fi
      checksum=$builds/$side/sha256
      if [ ! -f "$checksum" ]; then
        echo "job.sh diagnose: no build checksum for $side" >&2
        exit 1
      fi
      if ! sha256sum < "$binary" | cut -c 1-64 | cmp -s -- - "$checksum"; then
        echo "job.sh diagnose: probe checksum does not match the build for $side" >&2
        exit 1
      fi
      diagnostic_probes[$side]=$binary
    done
    mkdir -- "$output/base" "$output/head"
    connection=historical
    if [ "${REQUEST_COST_NATIVE:-}" = 1 ]; then connection=native; fi
    printf '%s\n' "${diagnostic_probes[base]##*/}" "${diagnostic_probes[head]##*/}" "$connection" > "$output/complete.tmp"
    plan=allocator-readings
    node "$kit/compare.mjs" --readings --allocator > "$output/$plan"
  fi
  began=$SECONDS
  turnover_started=no
  release_failed=no
  while read -r file script options; do
    # The plan puts turnover readings last. Take their captures just before them.
    if [ "$mode" = read ] && [ "$turnover_started" = no ] && [ "$script" = count.mjs ]; then
      name=${file#*-}
      case ",$turnover," in
        *,"${name%.json}",*)
          before=$SECONDS
          capture_answers "$turnover" turnover
          began=$((began + SECONDS - before))
          turnover_started=yes
          ;;
      esac
    fi
    for side in "${sides[@]}"; do
      if [ "$mode" = diagnose ]; then
        binary=${diagnostic_probes[$side]}
      elif [ "$releasing" = no ]; then
        binary=$(probe "$side")
        [ -n "$binary" ] || continue
      fi
      out=$output/$side/$file
      stdout=$out
      if [ "$releasing" = yes ]; then stdout=$output/release-reading.tmp; fi
      extra_args=()
      if [ "$script" = count.mjs ]; then extra_args=("${historical_args[@]}"); fi
      # The identical-binary path and release comparisons need no reach proof.
      if [ "${4:-}" = --reuse-identical ] && [ "${digests[base]}" != unbuilt ] &&
         [ "${digests[head]}" != unbuilt ] && [ "${digests[base]}" != "${digests[head]}" ]; then
        case "$file" in count-*.json) extra_args+=(--reach) ;; esac
      fi
      for attempt in 1 2; do
        echo "$(date +%T) $side $file, attempt $attempt"
        if [ "$releasing" = yes ]; then binary=$(release_probe "$side"); fi
        status=0
        # shellcheck disable=SC2086 # the options are words
        collect "$side" node "$kit/$script" "$binary" --cpu "$cpu" $options "${extra_args[@]}" > "$stdout" 2> "$out.said" < /dev/null || status=$?
        if [ "$status" = 0 ]; then
          if [ "$releasing" = yes ]; then
            digest=$(sha256sum < "$stdout")
            printf '%s %s %s %s\n' "$release_id" "$side" "$file" "${digest%% *}" >> "$output/release-readings"
            mv -- "$stdout" "$out"
          fi
          # Keep the reach lists in the sealed receipt, not in the job log.
          if [ "${extra_args[0]:-}" = --reach ]; then cat "$out.said"; else cat "$out"; fi
          rm "$out.said"
          break
        fi
        cat "$out.said"
        # A line an attempt: what timeout reported, else the kit's error, last line or status.
        why=${reading_end:-$(grep -m 1 '^Error: ' "$out.said" || tail -n 1 "$out.said")}
        case "$why" in *[![:space:]]*) ;; *) why="exit status $status, with nothing said" ;; esac
        echo "$why" >> "$out.refused"
        rm -f -- "$stdout" "$out.said"
        [ "$(date +%s)" -lt "$STOP_AT" ] || break
      done
      if [ "$mode" = diagnose ]; then
        digest=-
        if [ "$status" = 0 ]; then
          digest=$(sha256sum < "$out")
          digest=${digest%% *}
        fi
        printf '%s %s %s\n' "$side" "$file" "$digest" >> "$output/complete.tmp"
      fi
      if [ "$releasing" = yes ] && [ "$status" != 0 ]; then release_failed=yes; fi
    done
  done < "$output/$plan"
  if [ "$mode" = read ]; then echo "answers $answers_seconds" >> "$output/seconds"; fi
  echo "$plan $((SECONDS - began))" >> "$output/seconds"
  if [ "$releasing" = yes ]; then
    [ "$release_failed" = no ] || exit 1
    node "$kit/release.mjs" seal "$builds" "$release_id"
  fi
  if [ "$mode" = diagnose ]; then
    # Publish the commits and receipt digests only once the plan finishes.
    mv -- "$output/complete.tmp" "$output/complete"
  fi
  ;;
*) usage ;;
esac
