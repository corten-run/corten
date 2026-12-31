#!/usr/bin/env bash
set -euo pipefail

recipe=bench/workloads/test-tools.Dockerfile
repository=mcr.microsoft.com/playwright
platform=linux/amd64
version=$(node -p 'require("./package-lock.json").packages["node_modules/@playwright/test"].version')
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo 'Invalid locked Playwright version' >&2; exit 1; }
tag="$repository:v$version-noble"

docker_bounded() {
  local limit=$1
  shift
  timeout -k 5s "$limit" docker "$@"
}

pull_playwright() {
  local status
  docker_bounded 150s pull --platform "$platform" "$1" || {
    status=$?
    # Decide by status: timeout returns 124 past the deadline; a pull exiting 124 itself counts the same.
    [[ $status == 124 ]] || return "$status"
    docker_bounded 150s pull --platform "$platform" "$1"
  }
}

digest() {
  local sum
  sum=$(sha256sum -- "$1")
  printf '%s\n' "${sum%% *}"
}

canonical_base() {
  [[ "${1%@*}" == "$repository" && "${1##*@}" =~ ^sha256:[0-9a-f]{64}$ ]]
}

recipe_hashes() {
  sha256sum -- "$recipe" "$recipe.dockerignore" bench/fullstack/apps/aspnet-aot/apt-update.sh \
    scripts/benchmark-evidence-git.sh scripts/ci/benchmark-evidence-tools.sh package-lock.json
}

input_key() {
  canonical_base "$1" || { echo 'Expected a pinned Playwright image from the tooling registry' >&2; return 1; }
  {
    printf '%s\n' 'corten-evidence-git-inputs/v1' "$platform" "$tag" "$1"
    recipe_hashes
    sha256sum -- .github/workflows/benchmark-evidence.yml
  } | sha256sum | cut -d' ' -f1
}

binding() {
  {
    printf '%s\n' "$GITHUB_RUN_ID" "$GITHUB_SHA" "$platform" "$tag" "$1"
    recipe_hashes
  } | sha256sum | cut -d' ' -f1
}

resolved_base() {
  local base
  pull_playwright "$tag" >&2 || return
  base=$(docker_bounded 10s image inspect --format '{{index .RepoDigests 0}}' "$tag") || return
  canonical_base "$base" || { echo 'Expected a pinned Playwright image from the tooling registry' >&2; return 1; }
  printf '%s\n' "$base"
}

build_reused() {
  pull_playwright "$2"
  docker_bounded 3m build --platform "$platform" --build-arg PLAYWRIGHT_IMAGE="$2" \
    --build-arg GIT_TOOLING=git-reused -f "$recipe" -t corten-evidence-tools "$1"
}

reuse_main() (
  local directory=$1 base=$2 key=$3 checksum=$4 work
  shopt -s nullglob dotglob
  local -a archives=("$directory"/*)
  if ! canonical_base "$base" || [[ ! "$key" =~ ^[0-9a-f]{64}$ || "$key" != "$(input_key "$base")" \
    || ! "$checksum" =~ ^[0-9a-f]{64}$ ]]; then
    echo 'Benchmark Evidence main Git install does not match the declared build inputs' >&2
    return 1
  fi
  if [[ ${#archives[@]} != 1 || ! -f "${archives[0]}" || -L "${archives[0]}" \
    || "$checksum" != "$(digest "${archives[0]}")" ]]; then
    echo 'Benchmark Evidence main Git archive digest does not match the verified artifact' >&2
    return 1
  fi
  local archive=${archives[0]}
  if [[ "$(timeout -k 5s 15s unzip -Z1 "$archive")" != git-install.tar.gz ]]; then
    echo 'Benchmark Evidence main Git archive must contain only git-install.tar.gz' >&2
    return 1
  fi
  work=$(mktemp -d)
  trap 'rm -f -- "$work/git-install.tar.gz"; rmdir -- "$work"' EXIT
  timeout -k 5s 30s unzip -p "$archive" git-install.tar.gz > "$work/git-install.tar.gz"
  test -s "$work/git-install.tar.gz"
  echo 'Building the test image from the verified main-run Git install'
  build_reused "$work" "$base"
)

case "${1:-}" in
  export)
    archive=$2/git-install.tar.gz
    base=${3:-}
    if [[ -z "$base" ]]; then
      base=$(resolved_base)
    fi
    inputs=$(input_key "$base")
    docker_bounded 32m buildx build --platform "$platform" --build-arg PLAYWRIGHT_IMAGE="$base" \
      -f "$recipe" --target git-export --output "type=local,dest=$2" .
    checksum=$(digest "$archive")
    key=$(binding "$base")
    printf 'base=%s\nbinding=%s\nsha256=%s\ninput_key=%s\n' "$base" "$key" "$checksum" "$inputs" >> "$GITHUB_OUTPUT"
    printf 'Git install transfer: %s bytes; base: %s\n' "$(stat -c %s -- "$archive")" "$base"
    ;;
  reuse)
    archive=$2/git-install.tar.gz
    base=$3
    if ! canonical_base "$base" || [[ ! "$4" =~ ^[0-9a-f]{64}$ || ! "$5" =~ ^[0-9a-f]{64}$ \
      || "$4" != "$(binding "$base")" || "$5" != "$(digest "$archive")" ]]; then
      echo 'Benchmark Evidence Git install does not match this run and its build inputs' >&2
      exit 1
    fi
    echo 'Building the test image from the verified same-run Git install'
    build_reused "$2" "$base"
    ;;
  reuse-main)
    reuse_main "$2" "$3" "$4" "$5"
    ;;
  cold)
    echo 'Building the test image from the signed Git source'
    pull_playwright "$tag"
    docker_bounded 34m build --platform "$platform" --build-arg PLAYWRIGHT_IMAGE="$tag" \
      -f "$recipe" -t corten-evidence-tools .
    ;;
  input-key)
    input_key "$2"
    ;;
  base)
    resolved_base
    ;;
  *)
    echo 'Expected export, reuse, reuse-main, cold, input-key or base' >&2
    exit 2
    ;;
esac
