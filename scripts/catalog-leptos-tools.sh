#!/usr/bin/env bash
set -euo pipefail

# Runner-local only. Neither native runner receives different build arguments.
recipe=bench/fullstack/apps/leptos/Dockerfile
context=${recipe%/*}
buildkit=moby/buildkit@sha256:c5f8862f52499773af85bc07695b2379ef08e8002352b0df2c4864c91d78dabe
platform=linux/amd64

key() {
  test "$(uname -m)" = x86_64
  { printf '%s\n' "$buildkit" "$platform"; sha256sum "$recipe"; } | sha256sum | cut -d ' ' -f 1
}

case ${1:-} in
  key) key ;;
  create)
    builder=${2:?}
    docker buildx create --name "$builder" --driver docker-container \
      --driver-opt "image=$buildkit" --driver-opt default-load=true
    docker buildx inspect --bootstrap "$builder"
    ;;
  import)
    builder=${2:?}
    download=${3:?}
    expected=${4:?}
    cache=${5:?}
    [[ "$expected" =~ ^[a-f0-9]{64}$ ]]
    shopt -s nullglob dotglob
    archives=("$download"/*)
    if (( ${#archives[@]} != 1 )) || [[ ! -f "${archives[0]}" || -L "${archives[0]}" ]]; then
      echo 'Refusing Catalog tools cache: expected one archive.' >&2
      exit 1
    fi
    actual=$(sha256sum -- "${archives[0]}")
    if [[ "${actual%% *}" != "$expected" ]]; then
      echo 'Refusing Catalog tools cache: archive digest does not match the verified main run.' >&2
      exit 1
    fi
    mkdir -- "$cache"
    unzip -q "${archives[0]}" -d "$cache"
    test -s "$cache/index.json"
    test -s "$cache/oci-layout"
    test -d "$cache/blobs/sha256"
    docker buildx build --builder "$builder" --platform "$platform" --progress plain \
      --file "$recipe" --target tools --cache-from "type=local,src=$cache" \
      --output type=cacheonly "$context"
    ;;
  export)
    builder=${2:?}
    cache=${3:?}
    mkdir -- "$cache"
    docker buildx build --builder "$builder" --platform "$platform" --progress plain \
      --file "$recipe" --target tools --cache-to "type=local,dest=$cache,mode=max" \
      --output type=cacheonly "$context"
    du -sb -- "$cache"
    ;;
  *) exit 2 ;;
esac
