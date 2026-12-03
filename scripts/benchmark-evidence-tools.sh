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

binding() {
  {
    printf '%s\n' "$GITHUB_RUN_ID" "$GITHUB_SHA" "$platform" "$tag" "$1"
    sha256sum -- "$recipe" scripts/benchmark-evidence-git.sh scripts/benchmark-evidence-tools.sh package-lock.json .dockerignore
  } | sha256sum | cut -d' ' -f1
}

case "${1:-}" in
  export)
    archive=$2/git-install.tar.gz
    docker_bounded 150s pull --platform "$platform" "$tag"
    base=$(docker_bounded 10s image inspect --format '{{index .RepoDigests 0}}' "$tag")
    canonical_base "$base" || { echo 'Could not bind the Playwright image digest' >&2; exit 1; }
    docker_bounded 32m buildx build --platform "$platform" --build-arg PLAYWRIGHT_IMAGE="$base" \
      -f "$recipe" --target git-export --output "type=local,dest=$2" .
    checksum=$(digest "$archive")
    key=$(binding "$base")
    printf 'base=%s\nbinding=%s\nsha256=%s\n' "$base" "$key" "$checksum" >> "$GITHUB_OUTPUT"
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
    docker_bounded 150s pull --platform "$platform" "$base"
    docker_bounded 3m build --platform "$platform" --build-arg PLAYWRIGHT_IMAGE="$base" \
      --build-arg GIT_TOOLING=git-reused -f "$recipe" -t corten-evidence-tools "$2"
    ;;
  cold)
    echo 'Building the test image from the signed Git source'
    docker_bounded 150s pull --platform "$platform" "$tag"
    docker_bounded 34m build --platform "$platform" --build-arg PLAYWRIGHT_IMAGE="$tag" \
      -f "$recipe" -t corten-evidence-tools .
    ;;
  *)
    echo 'Expected export, reuse or cold' >&2
    exit 2
    ;;
esac
