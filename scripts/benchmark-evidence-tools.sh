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

digest() {
  local sum
  sum=$(sha256sum -- "$1")
  printf '%s\n' "${sum%% *}"
}

canonical_base() {
  [[ "${1%@*}" == "$repository" && "${1##*@}" =~ ^sha256:[0-9a-f]{64}$ ]]
}

recipe_hashes() {
  sha256sum -- "$recipe" scripts/benchmark-evidence-git.sh scripts/benchmark-evidence-tools.sh package-lock.json .dockerignore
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
  docker_bounded 150s pull --platform "$platform" "$tag" >&2
  base=$(docker_bounded 10s image inspect --format '{{index .RepoDigests 0}}' "$tag")
  canonical_base "$base" || { echo 'Expected a pinned Playwright image from the tooling registry' >&2; return 1; }
  printf '%s\n' "$base"
}

build_reused() {
  docker_bounded 150s pull --platform "$platform" "$2"
  docker_bounded 3m build --platform "$platform" --build-arg PLAYWRIGHT_IMAGE="$2" \
    --build-arg GIT_TOOLING=git-reused -f "$recipe" -t corten-evidence-tools "$1"
}

case "${1:-}" in
  export)
    archive=$2/git-install.tar.gz
    base=$(resolved_base)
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
    archive=$2/git-install.tar.gz
    # The consumer reaches here only after a digest-checked download by the selected run and artifact IDs.
    if ! canonical_base "$3" || [[ ! "$4" =~ ^[0-9a-f]{64}$ || "$4" != "$(input_key "$3")" \
      || ! -f "$archive" || ! -s "$archive" || -L "$archive" ]]; then
      echo 'Benchmark Evidence main Git install does not match the declared build inputs' >&2
      exit 1
    fi
    echo 'Building the test image from the verified main-run Git install'
    build_reused "$2" "$3"
    ;;
  cold)
    echo 'Building the test image from the signed Git source'
    docker_bounded 150s pull --platform "$platform" "$tag"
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
